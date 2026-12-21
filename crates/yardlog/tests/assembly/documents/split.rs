//! The split of an Assembly's work, which its intent holds: the sub-assemblies it splits into, in
//! order, each with its name, the aims it meets, its size and how its part is kept from the
//! system's users until the main Assembly ships.

use serde_json::{Value, json};
use yardlog::record::intent::{Size, SubPlan};

use super::intent::{held, whole};
use super::size::unread;
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{move_to, pass, read_back, send, started, write};
use crate::common::{context, main_agent};

/// The sub-assembly `name` that meets the aims `aims`, of size M, hidden by a flag.
fn sub(name: &str, aims: &Value) -> Value {
    json!({"name": name, "aims": aims, "size": "M", "hiddenBy": "A flag keeps it off."})
}

/// [`whole`]'s intent, whose two aims `split` splits.
fn split(split: &Value) -> Value {
    let mut batch = whole();
    batch["split"] = split.clone();
    batch
}

#[test]
fn an_intent_holds_its_split_in_order_each_sub_assembly_with_its_aims_size_and_hidden_by() {
    let mut log = started();
    let batch = split(&json!([
        sub("The shelf", &json!([1])),
        sub("The door", &json!([2]))
    ]));
    send(&mut log, &json!([batch]), 1);
    let planned = |name: &str, aim: u32| SubPlan {
        name: Some(name.to_owned()),
        aims: vec![aim],
        size: Some(Size::Medium),
        hidden_by: Some("A flag keeps it off.".to_owned()),
    };
    assert_eq!(
        held(&log).split,
        [planned("The shelf", 1), planned("The door", 2)]
    );
    assert_eq!(read_back(&log), log);
}

#[test]
fn an_intent_with_no_split_holds_none_and_its_assembly_runs_its_line_as_before() {
    let mut log = started();
    send(&mut log, &json!([whole()]), 1);
    assert_eq!(held(&log).split, []);
    let files = log.files();
    assert!(
        files.iter().all(|(_, text)| !text.contains("split:")),
        "{files:?}"
    );
    let mut log = started();
    let station = |log: &yardlog::YardLog| {
        let cycle = log.assembly().unwrap().current().unwrap();
        cycle.station.as_str().to_owned()
    };
    pass(&mut log, "order", "intent-agreed", 1);
    assert_eq!(station(&log), "specify");
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    assert_eq!(station(&log), "build");
}

#[test]
fn an_intent_written_again_without_a_split_keeps_the_split_it_held_and_clears_one_given_empty() {
    let mut log = started();
    let batch = split(&json!([sub("The shelf", &json!([1, 2]))]));
    write(&mut log, &json!([batch]), &context(&main_agent(), 1));
    let before = held(&log).split;
    assert_eq!(before.len(), 1);
    let mut again = whole();
    again["markdown"] = json!("Books lie on the wet floor.");
    write(&mut log, &json!([again]), &context(&main_agent(), 2));
    assert_eq!(held(&log).split, before);
    write(
        &mut log,
        &json!([split(&json!([]))]),
        &context(&main_agent(), 3),
    );
    assert_eq!(held(&log).split, []);
}

#[test]
fn a_split_that_names_an_aim_the_intent_does_not_hold_is_refused_naming_the_aim() {
    // The intent holds two aims and a thing it keeps, the point 3, which is no aim.
    let batch = split(&json!([
        sub("The shelf", &json!([1, 3])),
        sub("The door", &json!([2]))
    ]));
    let found = refused_sent(&started(), &json!([batch]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "split",
            "the sub-assembly 1 (\"The shelf\") names the aim 3"
        ),
        "{found:?}"
    );
    assert!(says(&found, "split", "aims are 1 to 2"), "{found:?}");
}

#[test]
fn a_split_that_gives_one_aim_to_two_sub_assemblies_is_refused_naming_the_aim_and_both() {
    let batch = split(&json!([
        sub("The shelf", &json!([1, 2])),
        sub("The door", &json!([2])),
        sub("The lamp", &json!([2])),
    ]));
    let found = refused_sent(&started(), &json!([batch]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        says(
            &found,
            "split",
            "the aim 2 is given to the sub-assembly 1 (\"The shelf\") and the sub-assembly 2 \
             (\"The door\") and the sub-assembly 3 (\"The lamp\")"
        ),
        "{found:?}"
    );
}

#[test]
fn a_sub_assembly_sent_lacking_a_part_is_refused_naming_its_number_and_what_it_lacks() {
    let batch = split(&json!([
        sub("The shelf", &json!([1])),
        {"aims": [2], "size": "S"},
        {"name": "The lamp", "aims": [], "hiddenBy": " "},
    ]));
    let found = refused_sent(&started(), &json!([batch]));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        says(
            &found,
            "split",
            "the sub-assembly 2 lacks `name`, `hiddenBy`"
        ),
        "{found:?}"
    );
    assert!(
        says(
            &found,
            "split",
            "the sub-assembly 3 (\"The lamp\") lacks `aims`, `size`, `hiddenBy`"
        ),
        "{found:?}"
    );
    let mut log = started();
    write(&mut log, &json!([batch]), &context(&main_agent(), 1));
    assert_eq!(held(&log).split.len(), 3);
    assert_eq!(read_back(&log), log);
}

#[test]
fn a_sub_assembly_that_gives_nothing_or_a_part_of_the_wrong_kind_is_refused_naming_its_number() {
    let cases = [
        (json!([{}]), "split.1", "gives none of"),
        (json!([{"hiddenBy": "  "}]), "split.1", "gives none of"),
        (json!(["The shelf"]), "split.1", "is not a mapping"),
        (
            json!([sub("A", &json!([1])), {"name": "B", "aims": [0]}]),
            "split.2.aims",
            "no aim's number",
        ),
        (
            json!([{"name": "B", "aims": ["one"]}]),
            "split.1.aims",
            "no aim's number",
        ),
        (
            json!([{"name": "B", "size": "XXL"}]),
            "split.1.size",
            "`S`, `M`, `L`, `XL`",
        ),
        (json!([{"name": "B", "owner": "Ada"}]), "split.1.owner", ""),
        (json!({"name": "B"}), "split", "is not a list"),
    ];
    for (given, field, words) in cases {
        let found = unread(&json!([split(&given)]));
        assert!(says(&found, field, words), "{given}: {found:?}");
    }
}

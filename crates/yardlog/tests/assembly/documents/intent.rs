//! The intent of an Assembly beside its words: the aims the work is held to, each with its reason,
//! what the work keeps as it is and what it leaves out, and the numbers of its points.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::answered::points;
use yardlog::record::body::{Body, Verdict};
use yardlog::record::intent::{Intent, Reasoned};

use crate::assembly::refusals::{refused, refused_sent, says};
use crate::assembly::{decide, facts, read_back, send, sized, started, write};
use crate::common::{context, handle, main_agent};

/// The intent `fields` give, serving its gate, with its size unless they leave it out as null.
pub(super) fn intent(fields: &Value) -> Value {
    let mut block = json!({"id": "intent", "kind": "approval", "stage": "order",
                           "title": "A shelf for books", "markdown": "Books lie on the floor.",
                           "gate": "intent-agreed", "size": sized()});
    for (name, value) in fields.as_object().unwrap() {
        block[name] = value.clone();
    }
    block
}

pub(super) fn whole() -> Value {
    intent(&json!({
        "aims": [{"aim": "A shelf holds the books.", "because": "Books on the floor get wet."},
                 {"aim": "It stands by the door.", "because": "The person's choice."}],
        "keeps": ["The floor stays as it is."],
        "leavesOut": [{"what": "A second shelf.", "because": "One holds them all."}]
    }))
}

pub(super) fn held(log: &YardLog) -> Intent {
    match &log.find(&handle("intent")).unwrap().current().body {
        Body::Approval(approval) => approval.intent.clone(),
        other => panic!("not an approval: {other:?}"),
    }
}

fn reasoned(what: &str, because: &str) -> Reasoned {
    Reasoned {
        what: what.to_owned(),
        because: Some(because.to_owned()),
    }
}

#[test]
fn an_intent_holds_its_aims_with_their_reasons_what_it_keeps_and_what_it_leaves_out() {
    let mut log = started();
    send(&mut log, &json!([whole()]), 1);
    let intent = held(&log);
    assert_eq!(
        intent.aims,
        [
            reasoned("A shelf holds the books.", "Books on the floor get wet."),
            reasoned("It stands by the door.", "The person's choice."),
        ]
    );
    assert_eq!(intent.keeps, ["The floor stays as it is."]);
    assert_eq!(
        intent.leaves_out,
        [reasoned("A second shelf.", "One holds them all.")]
    );
    assert_eq!(read_back(&log), log);
}

#[test]
fn the_points_of_an_intent_are_its_aims_and_then_what_it_keeps_numbered_from_one() {
    let mut log = started();
    send(&mut log, &json!([whole()]), 1);
    let intent = held(&log);
    let points: Vec<(u32, &str, bool)> = points(&intent)
        .map(|point| (point.number, point.words, point.because.is_some()))
        .collect();
    assert_eq!(
        points,
        [
            (1, "A shelf holds the books.", true),
            (2, "It stands by the door.", true),
            (3, "The floor stays as it is.", false),
        ]
    );
}

#[test]
fn an_intent_may_keep_nothing_and_leave_nothing_out() {
    let mut log = started();
    let aims = json!({"aims": [{"aim": "A shelf.", "because": "The floor is wet."}]});
    send(&mut log, &json!([intent(&aims)]), 1);
    assert_eq!(held(&log).keeps, Vec::<String>::new());
    assert_eq!(held(&log).leaves_out, []);
    assert_eq!(read_back(&log), log);
}

#[test]
fn an_intent_sent_with_no_aim_is_refused_and_its_draft_is_written() {
    for fields in [
        json!({}),
        json!({"aims": []}),
        json!({"keeps": ["The floor."]}),
    ] {
        let batch = json!([intent(&fields)]);
        let found = refused_sent(&started(), &batch);
        assert!(says(&found, "aims", "holds no aim"), "{found:?}");
        write(&mut started(), &batch, &context(&main_agent(), 1));
    }
}

#[test]
fn an_intent_sent_with_an_aim_or_a_thing_left_out_without_its_reason_is_refused_naming_it() {
    for because in [json!(null), json!(" \n")] {
        let aims = json!([{"aim": "A shelf.", "because": "The floor is wet."},
                          {"aim": "By the door.", "because": because}]);
        let batch = json!([intent(&json!({"aims": aims}))]);
        let found = refused_sent(&started(), &batch);
        assert!(says(&found, "aims", "By the door."), "{found:?}");
        assert!(!says(&found, "aims", "A shelf."), "{found:?}");
        write(&mut started(), &batch, &context(&main_agent(), 1));

        let left = json!([{"what": "A second shelf.", "because": because}]);
        let aims = json!([{"aim": "A shelf.", "because": "The floor is wet."}]);
        let batch = json!([intent(&json!({"aims": aims, "leavesOut": left}))]);
        let found = refused_sent(&started(), &batch);
        assert!(says(&found, "leavesOut", "A second shelf."), "{found:?}");
    }
}

#[test]
fn an_intent_written_again_keeps_each_field_it_leaves_out_and_clears_one_given_empty() {
    let mut log = started();
    write(&mut log, &json!([whole()]), &context(&main_agent(), 1));
    let before = held(&log);
    write(
        &mut log,
        &json!([intent(&json!({}))]),
        &context(&main_agent(), 2),
    );
    assert_eq!(held(&log), before);
    let fields = json!({"keeps": [], "leavesOut": []});
    write(
        &mut log,
        &json!([intent(&fields)]),
        &context(&main_agent(), 3),
    );
    assert_eq!(held(&log).aims, before.aims);
    assert_eq!(held(&log).keeps, Vec::<String>::new());
    assert_eq!(held(&log).leaves_out, []);
}

#[test]
fn a_block_other_than_an_intent_written_with_an_intents_field_is_refused_naming_the_field() {
    for (field, value) in [
        ("aims", json!([{"aim": "A shelf.", "because": "Wet."}])),
        ("keeps", json!(["The floor."])),
        (
            "leavesOut",
            json!([{"what": "A lamp.", "because": "Later."}]),
        ),
        ("size", sized()),
        ("split", json!([{"name": "The shelf.", "aims": [1]}])),
    ] {
        let mut block = json!({"id": "a", "kind": "approval", "stage": "ship", "title": "Ship",
                               "markdown": "Push it.", "gate": "ship-approved"});
        block[field] = value;
        let found = refused(&started(), &json!([block]));
        assert!(says(&found, field, "only the intent"), "{found:?}");
    }
}

#[test]
fn an_agreed_intent_is_rewritten_past_order_in_none_of_its_parts() {
    let mut log = started();
    send(&mut log, &json!([whole()]), 1);
    decide(&mut log, "intent", Verdict::Approved, 2, &facts());
    crate::assembly::move_to(&mut log, "order", "specify", 3);
    for (field, value) in [
        ("markdown", json!("Something else.")),
        ("aims", json!([{"aim": "Two shelves.", "because": "Wet."}])),
        ("keeps", json!([])),
        (
            "leavesOut",
            json!([{"what": "A lamp.", "because": "Later."}]),
        ),
        (
            "size",
            json!({"size": "XL", "source": "history",
                   "reach": {"features": 6, "requirements": 20, "criteria": 40, "parts": 3,
                             "tasks": 12}}),
        ),
        (
            "split",
            json!([{"name": "The shelf.", "aims": [1, 2], "size": "M",
                    "hiddenBy": "Nobody is told of it."}]),
        ),
    ] {
        let mut batch = whole();
        batch[field] = value;
        let found = refused(&log, &json!([batch]));
        assert!(
            says(
                &found,
                field,
                "only once the Assembly is sent back to Intent"
            ),
            "{field}: {found:?}"
        );
    }
    write(&mut log, &json!([whole()]), &context(&main_agent(), 5));
}

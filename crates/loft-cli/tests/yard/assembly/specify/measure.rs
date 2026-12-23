//! The measure of an Assembly's spec diff through the commands: a read gives the size its nodes
//! measure, with the numbers it came from, beside the size the intent holds, from the
//! `spec-change` view it follows; for a main Assembly, each part's measure from the answer of the
//! approval that follows that view, each sub-assembly's beside the size the split gives it and
//! the main's own last. A dropped sub-assembly, and a sub-assembly's own spec diff, is given none.

use serde_json::{Value, json};

use super::SHARE;
use super::parts::{ADD_A_BOOK, ADD_A_BOOK_FILE, SHARE_A_LIST, main_building, main_specifying};
use super::sub_assembly::{at_once, main_planned, read, sub_started, viewed, write_in};
use crate::common::yard::Yard;
use crate::yard::assembly::{answering, approve, assembly, specified, specifying};

/// Changes the criterion of Share a list.
fn share_changed(yard: &Yard) {
    yard.scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
}

/// Changes the criterion of Add a book.
fn book_changed(yard: &Yard) {
    yard.scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf.",
        "appears on the shelf at once.",
    );
}

/// The measure of the spec diff, as session `s1`'s read gives it.
fn measure(yard: &Yard) -> Value {
    assembly(yard)["specDiff"]["measure"].clone()
}

/// The size S, measured from `criteria` criteria and no Feature or Requirement.
fn criteria(criteria: u32) -> Value {
    json!({"size": "S", "features": 0, "requirements": 0, "criteria": criteria})
}

/// The batch that records the view `view` of the main's spec diff, and, where `sent` says, sends
/// after it the approval `spec`, which names Add a book under the first aim and Share a list under
/// the second.
fn main_spec_diff(view: &str, sent: bool) -> String {
    let mut batch = vec![json!({"id": view, "kind": "loft", "stage": "specify",
                                "view": "spec-change"})];
    if sent {
        batch.push(
            json!({"id": "spec", "kind": "approval", "stage": "specify", "title": "spec",
                          "gate": "spec-approved",
                          "answers": [{"to": 1, "metBy": [ADD_A_BOOK]},
                                      {"to": 2, "metBy": [SHARE_A_LIST]}]}),
        );
    }
    Value::Array(batch).to_string()
}

#[test]
fn a_read_gives_the_spec_diff_s_measure_and_its_numbers_beside_the_size_the_intent_holds() {
    let yard = specifying(Yard::with_spec());
    share_changed(&yard);
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let mut expected = criteria(1);
    expected["intentSize"] = json!("L");
    assert_eq!(measure(&yard), expected);
    approve(&yard, "spec");
    let diff = &assembly(&yard)["specDiff"];
    assert_eq!(diff["pinned"], true, "{diff}");
    assert_eq!(diff["measure"], expected);
}

#[test]
fn each_spec_diff_sent_for_approval_is_measured_from_the_spec_change_view_it_follows() {
    let yard = specifying(Yard::with_spec());
    share_changed(&yard);
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    book_changed(&yard);
    assert_eq!(
        measure(&yard)["criteria"],
        1,
        "the tree changed since the view"
    );
    let answers = json!([{"block": "spec", "verdict": "rejected", "reason": "Say more."}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
    let view = json!({"id": "again", "kind": "loft", "stage": "specify", "view": "spec-change"});
    let again = json!([view, answering("spec-2")]).to_string();
    let sent = yard.write("s1", &again, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    assert_eq!(measure(&yard)["criteria"], 2);
}

#[test]
fn a_main_s_parts_are_measured_from_the_answer_of_the_approval_that_follows_its_view() {
    let yard = main_specifying();
    share_changed(&yard);
    book_changed(&yard);
    let sent = yard.write("s1", &main_spec_diff("view", true), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let parts = measure(&yard)["parts"].clone();
    assert_eq!(parts.as_array().map(Vec::len), Some(3), "{parts}");
    // A view recorded after the approval is one no approval follows yet: it is measured whole.
    let later = yard.write("s1", &main_spec_diff("later", false), &[]);
    assert_eq!(later["outcome"], "written", "{later}");
    let mut whole = criteria(2);
    whole["intentSize"] = json!("L");
    assert_eq!(measure(&yard), whole);
}

#[test]
fn a_read_of_a_main_gives_each_part_s_measure_beside_the_split_s_size_and_the_main_s_own_last() {
    let yard = main_building();
    let parts = [
        json!({"subAssembly": 1, "name": "Keep a shelf", "splitSize": "M"}),
        json!({"subAssembly": 2, "name": "Share it", "splitSize": "S"}),
        json!({"main": true}),
    ];
    let measured = [1, 1, 0].map(criteria);
    let parts: Vec<Value> = (parts.into_iter().zip(measured))
        .map(|(mut part, measured)| {
            part.as_object_mut()
                .unwrap()
                .extend(measured.as_object().unwrap().clone());
            part
        })
        .collect();
    let mut expected = criteria(2);
    expected["intentSize"] = json!("L");
    expected["parts"] = json!(parts);
    assert_eq!(measure(&yard), expected);
}

#[test]
fn a_dropped_sub_assembly_is_given_no_measure_and_its_part_is_measured_as_the_main_s() {
    let yard = main_planned();
    let dropping = json!([{"id": "share", "kind": "task", "stage": "build", "title": "share",
                           "state": "dropped", "reason": "Sharing waits."}]);
    let written = yard.write("s1", &dropping.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let parts = measure(&yard)["parts"].clone();
    assert_eq!(
        parts[1],
        json!({"subAssembly": 2, "name": "Share it", "dropped": true})
    );
    let mut main = criteria(1);
    main["main"] = json!(true);
    assert_eq!(parts[2], main);
}

#[test]
fn a_sub_assembly_s_spec_diff_is_given_no_measure() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    at_once(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let diff = &read(&yard, &git, &sub)["yardLog"]["assembly"]["specDiff"];
    assert!(diff.is_object(), "{diff}");
    assert_eq!(diff.get("measure"), None, "{diff}");
    assert!(
        measure(&yard).is_object(),
        "the main's spec diff is measured"
    );
}

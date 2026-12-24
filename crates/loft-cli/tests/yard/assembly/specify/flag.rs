//! The flag a spec diff's measure raises, through the commands: a read gives the flag of a spec
//! diff with no split that measures L or XL, with that size, and of a main Assembly's spec diff a
//! part of which measures L or XL, with each such part; and a flagged spec diff is sent, approved
//! and rejected as any other.

use serde_json::{Value, json};

use super::SHARE;
use super::parts::{self, main_specifying};
use super::sub_assembly::at_once;
use crate::common::yard::{Yard, block};
use crate::yard::assembly::{answering, approve, assembly, gate_states, specified, specifying};

/// The Feature Remove a book, which neither aim of [`main_specifying`]'s intent names.
const REMOVE_A_BOOK: &str = "00000000-0000-4000-8000-00000000001f";
pub(super) const REMOVE_A_BOOK_FILE: &str = "products/reading-list/shelf/remove-a-book.yaml";

/// Adds `count` criteria to the last Requirement of the Feature in `file`, keyed from `from` on.
pub(super) fn grown(yard: &Yard, file: &str, from: usize, count: usize) {
    let criteria: Vec<String> = (from..from + count)
        .map(|at| {
            let key = format!("00000000-0000-4000-8000-{at:012x}");
            let name = format!("The shelf keeps the book numbered {at}.");
            format!("      - key: {key}\n        name: \"{name}\"\n")
        })
        .collect();
    yard.scratch.append(file, &criteria.concat());
}

/// The spec diff, as session `s1`'s read gives it.
fn spec_diff(yard: &Yard) -> Value {
    assembly(yard)["specDiff"].clone()
}

/// Writes `batch` as session `s1`, sending it, and says it was written.
fn sent(yard: &Yard, batch: &str) {
    let written = yard.write("s1", batch, &["--send"]);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_eq!(written["errors"], json!([]), "{written}");
}

/// The person answers the block `block` with `verdict` in the terminal.
fn decided(yard: &Yard, block: &str, verdict: &str) {
    let answers = json!([{"block": block, "verdict": verdict, "reason": "As it stands."}]);
    let answered = yard.answer("s1", &answers.to_string());
    assert_eq!(answered["outcome"], "answered", "{answered}");
}

/// Where the gate spec approved stands.
fn spec_approved(yard: &Yard) -> String {
    let states = gate_states(&assembly(yard));
    let (_, state) = (states.into_iter())
        .find(|(gate, _)| gate == "spec-approved")
        .unwrap();
    state
}

/// The batch that records the view `view` of a main's spec diff and sends after it the approval
/// `spec` of [`parts::spec_diff`], with, before them, the agent's decision that bears on Remove a
/// book.
fn main_spec_diff(view: &str) -> String {
    let removing = json!({"id": "removing", "kind": "decision", "stage": "specify",
                          "title": "Removing keeps books", "consequence": "A removed book is kept.",
                          "takenBy": "agent", "bearsOn": [REMOVE_A_BOOK]});
    let mut batch: Vec<Value> = serde_json::from_str(&parts::spec_diff(view)).unwrap();
    batch.insert(0, removing);
    Value::Array(batch).to_string()
}

/// [`main_specifying`], whose spec diff changes the criterion of Add a book, adds `share` criteria
/// to Share a list and `own` to Remove a book, and is sent.
fn main_sent(share: usize, own: usize) -> Yard {
    let yard = main_specifying();
    at_once(&yard.scratch);
    grown(&yard, SHARE, 0x200, share);
    grown(&yard, REMOVE_A_BOOK_FILE, 0x300, own);
    sent(&yard, &main_spec_diff("view"));
    yard
}

#[test]
fn a_read_gives_the_flag_of_a_spec_diff_with_no_split_with_the_size_that_raised_it() {
    let yard = specifying(Yard::with_spec());
    grown(&yard, SHARE, 0x200, 54);
    sent(&yard, &specified("view", "spec"));
    let diff = spec_diff(&yard);
    assert_eq!(diff["measure"]["size"], "M", "{diff}");
    assert_eq!(
        diff.get("flag"),
        None,
        "a spec diff that measures M: {diff}"
    );
    decided(&yard, "spec", "rejected");
    grown(&yard, SHARE, 0x200 + 54, 1);
    let view = json!({"id": "again", "kind": "loft", "stage": "specify", "view": "spec-change"});
    sent(&yard, &json!([view, answering("spec-2")]).to_string());
    let diff = spec_diff(&yard);
    assert_eq!(diff["measure"]["criteria"], 55, "{diff}");
    assert_eq!(diff["flag"], json!({"calls": "split", "size": "L"}));
}

#[test]
fn a_flagged_spec_diff_is_sent_approved_and_rejected_as_any_other() {
    let yard = specifying(Yard::with_spec());
    grown(&yard, SHARE, 0x200, 136);
    sent(&yard, &specified("view", "spec"));
    assert_eq!(spec_diff(&yard)["flag"]["size"], "XL");
    decided(&yard, "spec", "rejected");
    assert_ne!(spec_approved(&yard), "passed");
    let view = json!({"id": "again", "kind": "loft", "stage": "specify", "view": "spec-change"});
    sent(&yard, &json!([view, answering("spec-2")]).to_string());
    approve(&yard, "spec-2");
    assert_eq!(spec_approved(&yard), "passed");
    let diff = spec_diff(&yard);
    assert_eq!(diff["pinned"], true, "{diff}");
    assert_eq!(diff["flag"], json!({"calls": "split", "size": "XL"}));

    // A main Assembly's spec diff flagged for a part's measure.
    let main = main_sent(55, 0);
    assert_eq!(spec_diff(&main)["flag"]["calls"], "change of split");
    approve(&main, "spec");
    assert_eq!(spec_approved(&main), "passed");
}

#[test]
fn a_read_of_a_main_gives_the_flag_naming_each_part_that_raised_it_with_its_size() {
    let yard = main_sent(55, 136);
    let diff = spec_diff(&yard);
    let sizes: Vec<&Value> = (diff["measure"]["parts"].as_array().unwrap().iter())
        .map(|part| &part["size"])
        .collect();
    assert_eq!(sizes, ["S", "L", "XL"], "{diff}");
    let parts = json!([{"subAssembly": 2, "name": "Share it", "size": "L"},
                       {"main": true, "size": "XL"}]);
    assert_eq!(
        diff["flag"],
        json!({"calls": "change of split", "parts": parts})
    );
    let unflagged = main_sent(54, 0);
    let diff = spec_diff(&unflagged);
    assert_eq!(diff["measure"]["size"], "L", "{diff}");
    assert_eq!(diff.get("flag"), None, "{diff}");
}

#[test]
fn a_main_sent_back_to_order_is_never_flagged_as_calling_for_a_split_and_keeps_its_parts() {
    let yard = main_sent(55, 0);
    let diff = spec_diff(&yard);
    let flag = diff["flag"].clone();
    assert_eq!(flag["calls"], "change of split", "{diff}");
    decided(&yard, "spec", "rejected");
    let back = ["assembly", "back", "--session", "s1", "--to", "order"];
    let returned = yard.run(&[&back[..], &["--reason", "Split it again."]].concat());
    assert!(returned.status.success(), "{returned:?}");
    let diff = spec_diff(&yard);
    assert_eq!(diff["flag"], flag, "{diff}");
    assert!(diff["measure"]["parts"].is_array(), "{diff}");
}

#[test]
fn a_view_recorded_after_a_waiting_approval_leaves_the_measure_and_flag_of_the_view_it_follows() {
    let yard = main_sent(55, 0);
    let diff = spec_diff(&yard);
    let flag = json!({"calls": "change of split",
                      "parts": [{"subAssembly": 2, "name": "Share it", "size": "L"}]});
    assert_eq!(diff["flag"], flag, "{diff}");
    let later = json!([{"id": "later", "kind": "loft", "stage": "specify",
                        "view": "spec-change"}]);
    let written = yard.write("s1", &later.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_ne!(spec_approved(&yard), "passed");
    let diff = spec_diff(&yard);
    assert_eq!(diff["flag"], flag, "{diff}");
    assert!(diff["measure"]["parts"].is_array(), "{diff}");
}

#[test]
fn a_waiting_spec_diff_is_the_view_it_measures_though_a_later_view_changes_its_nodes() {
    let yard = main_sent(55, 0);
    grown(&yard, REMOVE_A_BOOK_FILE, 0x300, 3);
    let later = json!([{"id": "later", "kind": "loft", "stage": "specify",
                        "view": "spec-change"}]);
    let written = yard.write("s1", &later.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_ne!(spec_approved(&yard), "passed");
    let read = yard.read("s1", &[]);
    let followed = &block(&read, "view")["key"];
    let diff = &read["yardLog"]["assembly"]["specDiff"];
    let counted: u64 = (diff["counts"].as_array().unwrap().iter())
        .filter(|count| count["kind"] == "criterion")
        .flat_map(|count| ["added", "changed", "removed"].map(|list| count[list].as_u64()))
        .map(Option::unwrap)
        .sum();
    assert_eq!(
        (&diff["view"], &diff["measure"]["criteria"]),
        (followed, &json!(counted)),
        "{diff}"
    );
}

#[test]
fn a_spec_diff_with_no_split_sent_back_to_order_is_flagged_by_the_intent_last_agreed() {
    let yard = specifying(Yard::with_spec());
    grown(&yard, SHARE, 0x200, 55);
    let view = json!([{"id": "view", "kind": "loft", "stage": "specify",
                       "view": "spec-change"}]);
    let written = yard.write("s1", &view.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let flag = json!({"calls": "split", "size": "L"});
    assert_eq!(spec_diff(&yard)["flag"], flag);
    let back = ["assembly", "back", "--session", "s1", "--to", "order"];
    let returned = yard.run(&[&back[..], &["--reason", "Split it."]].concat());
    assert!(returned.status.success(), "{returned:?}");
    let diff = spec_diff(&yard);
    assert_eq!(diff["measure"]["size"], "L", "{diff}");
    assert_eq!(diff["flag"], flag, "{diff}");
}

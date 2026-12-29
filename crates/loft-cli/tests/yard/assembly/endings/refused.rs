//! What an agent's change to a merged Assembly gives: the command that meets the merge first
//! records it, and then refuses the change, saying that the Assembly is shipped, as every later
//! one does.

use serde_json::Value;
use software_plant::Clock;

use super::{approved_to_ship, merged_by, read_at};
use crate::common::EPOCH;
use crate::common::yard::{Yard, document};
use crate::yard::assembly::ASK_AT_ORDER;

/// An Assembly at Ship that its base branch took in 900 seconds after the epoch the Assembly was
/// made at, and that no command has opened since.
fn merged_unseen() -> Yard {
    let mut yard = approved_to_ship();
    merged_by(&mut yard, "5e5e5e5", EPOCH + 900);
    yard.clock = Clock::fixed(EPOCH + 1_000);
    yard
}

/// Asserts that `refused` refuses a change since the Assembly is shipped.
fn says_shipped(refused: &Value) {
    assert_eq!(refused["outcome"], "refused", "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("the Assembly is shipped"), "{message}");
}

#[test]
fn a_write_that_meets_the_merge_first_records_the_merge_and_nothing_of_its_batch() {
    let before = approved_to_ship().read("s1", &[]);
    let mut yard = merged_unseen();
    let output = yard.run_with(&["write", "--session", "s1"], ASK_AT_ORDER);
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    says_shipped(&refused);
    let read = read_at(&mut yard, 2_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "5e5e5e5", "{merged}");
    assert_eq!(merged["act"]["at"], "2026-01-01T00:16:40Z", "{merged}");
    let revision = before["revision"].as_u64().unwrap() + 1;
    assert_eq!(read["revision"], revision, "the merge is the only change");
    assert_eq!(refused["revision"], revision);
    let count = |read: &Value| read["stages"].as_array().unwrap().len();
    assert_eq!(count(&read), count(&before));
}

#[test]
fn every_change_refused_once_the_merge_is_recorded_says_that_the_assembly_is_shipped() {
    let yard = merged_unseen();
    for (command, args) in [
        ("task", &["task", "work", "--state", "active"][..]),
        ("close", &["close"]),
        ("close", &["close", "--drop", "No longer wanted."]),
        (
            "assembly-back",
            &["assembly", "back", "--to", "build", "--reason", "Redo it."],
        ),
    ] {
        // The first of them records the merge, and every one is refused alike.
        let output = yard.run(&[args, &["--session", "s1"]].concat());
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        says_shipped(&document(command, &output));
    }
}

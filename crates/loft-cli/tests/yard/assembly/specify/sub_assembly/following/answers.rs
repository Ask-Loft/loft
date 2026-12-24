//! The person's answer to a base-move question through the commands: one that names a station
//! sends the Assembly back there, the return's reason naming the move's commit and the files and
//! the spec nodes it touched; going on, or rebasing, keeps it at its station.

use serde_json::Value;

use super::{ABSENT, ABSENT_NAME, TIP, answered_with, asking, at_qa, touching};
use crate::common::yard::Yard;
use crate::yard::assembly::assembly;

/// The Assembly of [`at_qa`] after the person answered its base-move question on a move that
/// touches it, which its branch holds where `held` says, with `label`.
fn answered(label: &str, held: bool) -> (Yard, Value) {
    let mut yard = at_qa();
    yard.git = touching(yard.git.clone(), held);
    let sent = yard.write("s1", &asking("moved", "qa", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    answered_with(&yard, "moved", label);
    let assembly = assembly(&yard);
    (yard, assembly)
}

#[test]
fn a_base_move_question_answered_with_a_station_sends_the_assembly_back_naming_the_move() {
    for (label, held, to) in [
        ("Rebase and go back to Build", false, "build"),
        ("Go back to Specify", true, "specify"),
    ] {
        let (_, assembly) = answered(label, held);
        assert_eq!(assembly["station"], to, "{assembly}");
        let back = assembly["returns"].as_array().unwrap().last().unwrap();
        assert_eq!((&back["from"], &back["to"]), (&"qa".into(), &to.into()));
        let reason = back["reason"].as_str().unwrap();
        assert!(reason.contains(TIP), "{reason}");
        // A move the branch lacks touched these when the question was sent; one the branch holds,
        // with no rebase kept, what a rebase brought, which is nothing here.
        if !held {
            for named in ["`src/shelf.rs`", ABSENT, ABSENT_NAME] {
                assert!(reason.contains(named), "{named}: {reason}");
            }
        }
        // The return is the person's, as an issue's answer makes it.
        assert_eq!(
            back["returned"]["act"]["by"]["name"], "Ada Reader",
            "{back}"
        );
    }
}

#[test]
fn a_base_move_question_answered_to_go_on_or_to_rebase_keeps_the_assembly_at_its_station() {
    for label in ["Go on", "Rebase"] {
        let (_, assembly) = answered(label, false);
        assert_eq!(assembly["station"], "qa", "{label}: {assembly}");
        let returns = assembly["returns"].as_array().map_or(0, Vec::len);
        assert_eq!(returns, 0, "{label}: {assembly}");
    }
}

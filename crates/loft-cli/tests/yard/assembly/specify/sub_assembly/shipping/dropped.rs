//! A sub-assembly's drop, with the person's reason, reaching its main: the main's task for it
//! dropped with that reason, in an Act of the main's Yard Log apart from the sub-assembly's; and,
//! where no worktree on the main's branch holds the main's Yard Log, the drop recorded in the
//! sub-assembly alone.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::{MAIN, main_planned};
use super::{AGENT, alone, in_tree, read_in, sub_started};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block};

/// The person's reason for the drop.
const REASON: &str = "Shelves wait for next year.";

/// `loft yard close --drop` with [`REASON`] by the sub-assembly's agent in its worktree `sub`,
/// with git answering from `git`: its exit status and document.
fn dropped(yard: &Yard, git: &GitScenario, sub: &Scratch) -> (Option<i32>, Value) {
    let args = ["close", "--drop", REASON];
    in_tree(yard, git, (sub, AGENT), ("close", &args))
}

#[test]
fn a_sub_assembly_s_drop_drops_its_main_s_task_with_the_reason_in_the_main_s_own_act() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard);
    let revision = yard.read("s1", &[])["revision"].as_u64().unwrap();
    let (code, closed) = dropped(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{closed}");
    assert_eq!(closed["outcome"], "dropped");
    let main = yard.read("s1", &[]);
    assert_eq!(main["revision"], revision + 1, "one Act of the main's own");
    let told = json!({"told": true, "key": main["yardLog"]["key"], "branch": MAIN,
                      "task": "shelf", "revision": revision + 1});
    assert_eq!(closed["main"], told);
    let task = &block(&main, "shelf")["version"];
    assert_eq!(task["body"]["state"], "dropped", "{task}");
    assert_eq!(task["body"]["reason"], REASON);
    assert_eq!(task["act"]["revision"], revision + 1);
    let read = read_in(&yard, &git, (&sub, AGENT));
    assert_eq!(read["yardLog"]["assembly"]["state"], "dropped");
    assert_eq!(read["yardLog"]["assembly"]["dropped"]["reason"], REASON);
    assert_ne!(read["yardLog"]["key"], main["yardLog"]["key"]);
}

#[test]
fn where_no_worktree_holds_the_main_s_yard_log_the_drop_is_recorded_in_the_sub_assembly_alone() {
    let yard = main_planned();
    let (sub, _) = sub_started(&yard);
    let before = snapshot(&yard.scratch.0);
    let git = alone(&yard, &sub);
    let (code, closed) = dropped(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{closed}");
    assert_eq!(closed["outcome"], "dropped");
    assert_eq!(closed["main"]["told"], false, "{closed}");
    let why = closed["main"]["why"].as_str().unwrap();
    assert!(
        why.contains("no worktree on the main Assembly's branch"),
        "{why}"
    );
    assert!(
        snapshot(&yard.scratch.0) == before,
        "the main's tree changed"
    );
    let read = read_in(&yard, &git, (&sub, AGENT));
    assert_eq!(read["yardLog"]["assembly"]["state"], "dropped");
}

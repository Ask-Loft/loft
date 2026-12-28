//! A sub-assembly's part after a rebase of its main rewrote the commit that holds the state root of
//! the main's approved spec diff: the brief at Specify names the rewritten commit, and a
//! `spec-change` view is compared with the part as that commit holds it, though git's reflog
//! still keeps the commit the rebase replaced.

use serde_json::json;
use software_plant::GitScenario;

use super::{
    MAIN, PINNED, at_once, committing_spec, document, holding, main_planned, path, run,
    sub_started, viewed, write_in,
};
use crate::common::Scratch;
use crate::common::yard::Yard;

/// The commit of the base onto which the main's branch was rebased.
const ONTO: &str = "6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a";

/// The commit the rebase made of [`PINNED`], whose `spec/` holds the main's as the person approved
/// it.
const REWRITTEN: &str = "6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b";

/// `git` after a rebase of the main's branch onto [`ONTO`], whose `spec/` holds the Reading List,
/// which rewrote the main's commit of `spec/` as [`REWRITTEN`], whose `spec/` holds `yard`'s main
/// as it now is; [`PINNED`] stays as git's reflog keeps it.
fn rebased(yard: &Yard, git: GitScenario) -> GitScenario {
    let onto = Scratch::with_reading_list();
    let git = git.base("refs/heads/develop", ONTO).base("onto", ONTO);
    let git = holding(git, ("onto", &onto), 0x6000);
    let git = committing_spec(git, ONTO, &[REWRITTEN]).base("rewritten", REWRITTEN);
    holding(git, ("rewritten", &yard.scratch), 0x7000)
}

#[test]
fn after_a_rebase_of_the_main_the_part_is_compared_with_the_rewritten_commit_the_brief_names() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let git = rebased(&yard, git);
    let tree = path(&sub);
    let args = ["assembly", "brief", "--session", "s1", "--tree", &tree];
    let output = run(&yard, &git, &args);
    let text = document("assembly-brief", &output)["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let held = format!("which the commit `{REWRITTEN}` of the main's branch `{MAIN}` holds.");
    assert!(text.contains(&held), "{text}");
    assert!(!text.contains(PINNED), "{text}");
    at_once(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}), "{written}");
}

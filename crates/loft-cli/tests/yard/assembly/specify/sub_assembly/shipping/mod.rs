//! A split feature shipped through the commands, its sub-assembly Keep a shelf run by an agent of
//! its own in a worktree beside its main's: the sub-assembly's merge and its drop reach the main,
//! the main's agent records a sub-assembly's merge by naming its task, the main's last session is
//! told of the merge, QA's proof of the main covers its whole approved spec diff, and the main
//! ships on its sub-assemblies' merges.

mod dropped;
mod from_main;
mod merged;
mod noticed;
mod proof;
mod ship;

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{ADDED, MAIN, SUB, at_once, path, run, sub_git, viewed};
use crate::common::Scratch;
use crate::common::yard::{HEAD, Yard, document};
use crate::yard::assembly::{CHECK, gated, moving};

/// The session of the sub-assembly's agent, apart from the main's `s1`.
pub const AGENT: &str = "s2";

/// The commit that merged the sub-assembly's pull request into the base.
pub const MERGE: &str = "3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e3e";

/// The address of the sub-assembly's pull request.
pub const URL: &str = "https://forge.example/shelf/pull/8";

/// `loft yard <args>` by the agent of session `session` in the worktree `tree`, with git
/// answering from `git`: its exit status and the document `loft yard <command>`'s schema holds.
pub fn in_tree(
    yard: &Yard,
    git: &GitScenario,
    (tree, session): (&Scratch, &str),
    (command, args): (&str, &[&str]),
) -> (Option<i32>, Value) {
    let tree = path(tree);
    let all = [args, &["--session", session, "--tree", &tree]].concat();
    let output = run(yard, git, &all);
    (output.status.code(), document(command, &output))
}

/// `batch`, written with `extra` arguments by the agent of session `session` in the worktree
/// `tree`, with git answering from `git`; it is written.
pub fn written(
    yard: &Yard,
    git: &GitScenario,
    (tree, session): (&Scratch, &str),
    batch: &Value,
    extra: &[&str],
) {
    let input = yard.scratch.home().join("batch.json");
    fs::write(&input, batch.to_string()).unwrap();
    let input = input.display().to_string();
    let args = [&["write", "--input", &input][..], extra].concat();
    let (code, written) = in_tree(yard, git, (tree, session), ("write", &args));
    assert_eq!(code, Some(0), "{written}");
}

/// The person approves `block` of the Yard Log in the worktree `tree` in the terminal, as the
/// agent of session `session` records it, with git answering from `git`.
pub fn approved(yard: &Yard, git: &GitScenario, (tree, session): (&Scratch, &str), block: &str) {
    let input = yard.scratch.home().join("answers.json");
    let answers = json!([{ "block": block, "verdict": "approved" }]);
    fs::write(&input, answers.to_string()).unwrap();
    let input = input.display().to_string();
    let args = ["answer", "--input", &input];
    let (code, answered) = in_tree(yard, git, (tree, session), ("answer", &args));
    assert_eq!(code, Some(0), "{answered}");
}

/// A read by the agent of session `session` of the Yard Log in the worktree `tree`.
pub fn read_in(yard: &Yard, git: &GitScenario, (tree, session): (&Scratch, &str)) -> Value {
    in_tree(yard, git, (tree, session), ("read", &["read"])).1
}

/// The sub-assembly Keep a shelf started by its own agent, [`AGENT`], from `yard`'s main, in a
/// worktree cut from the base `develop`, which holds the Reading List as it was, with git as that
/// worktree sees it.
pub fn sub_started(yard: &Yard) -> (Scratch, GitScenario) {
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let git = sub_git(yard, &sub, &based);
    let parent = format!("{MAIN}:shelf");
    let args = ["assembly", "start", "--parent", &parent];
    let (code, started) = in_tree(yard, &git, (&sub, AGENT), ("assembly-start", &args));
    assert_eq!(code, Some(0), "{started}");
    (sub, git)
}

/// [`sub_started`], its part accepted, its plan approved, its check passed at QA with its proof,
/// and its ship request approved by the person: its agent at Ship.
pub fn sub_at_ship(yard: &Yard) -> (Scratch, GitScenario) {
    let (sub, git) = sub_started(yard);
    let by = (&sub, AGENT);
    at_once(&sub);
    written(yard, &git, by, &viewed("view"), &[]);
    proved(yard, &git, by);
    let request: Value =
        serde_json::from_str(&gated("ship-request", "ship", "ship-approved")).expect("a batch");
    written(yard, &git, by, &request, &["--send"]);
    approved(yard, &git, by, "ship-request");
    let shipping: Value = serde_json::from_str(&moving("qa", "ship")).expect("a batch");
    written(yard, &git, by, &shipping, &[]);
    (sub, git)
}

/// The sub-assembly in the worktree `by` names, its part accepted, taken through Build to QA by
/// the agent of the session `by` names, with git answering from `git`: its plan approved, its
/// task, which serves [`ADDED`], done, its check passed at QA and its proof recorded.
pub fn proved(yard: &Yard, git: &GitScenario, by: (&Scratch, &str)) {
    let work = |state: &str| {
        json!({"id": "work", "kind": "task", "stage": "build", "title": "Keep it", "state": state,
               "serves": [ADDED]})
    };
    let plan = json!([{"id": "plan", "kind": "plan", "stage": "build", "title": "plan",
                       "markdown": "Agreed.", "gate": "plan-approved"}, work("open")]);
    written(yard, git, by, &plan, &["--send"]);
    approved(yard, git, by, "plan");
    let checked = json!([{"id": "specify", "kind": "stage", "title": "specify", "status": "done"},
                         {"id": "build", "kind": "stage", "title": "build", "status": "done"},
                         {"id": "qa", "kind": "stage", "title": "qa", "status": "active",
                          "checks": [CHECK]}, work("done")]);
    written(yard, git, by, &checked, &[]);
    let (code, started) = in_tree(
        yard,
        git,
        by,
        ("assembly-run", &["assembly", "run", "--command", CHECK]),
    );
    assert_eq!(code, Some(0), "{started}");
    let run = started["runs"][0]["key"].as_str().unwrap().to_owned();
    let end = ["assembly", "run", "--end", &run, "--exit", "0"];
    let (code, ended) = in_tree(yard, git, by, ("assembly-run", &end));
    assert_eq!(code, Some(0), "{ended}");
    let proof = json!([{"id": "proof", "kind": "loft", "stage": "qa", "view": "trace"}]);
    written(yard, git, by, &proof, &[]);
}

/// `loft yard assembly pr` recording the sub-assembly's pull request merged by [`MERGE`], with
/// `extra` arguments, by the agent of session `session` in the worktree `tree`, with git
/// answering from `git`: its exit status and document.
pub fn merged_in(
    yard: &Yard,
    git: &GitScenario,
    by: (&Scratch, &str),
    extra: &[&str],
) -> (Option<i32>, Value) {
    let named = ["assembly", "pr", "--url", URL, "--number", "8"];
    let merged = ["--state", "merged", "--merge-commit", MERGE];
    let args = [&named[..], &merged, extra].concat();
    in_tree(yard, git, by, ("assembly-pr", &args))
}

/// git as the main's worktree sees it, beside the worktree of each of `others` on its branch.
pub fn main_git(yard: &Yard, others: &[(&Scratch, &str)]) -> GitScenario {
    let mut git = yard
        .git
        .clone()
        .with_worktree(&path(&yard.scratch), HEAD, Some(MAIN));
    for (other, on) in others {
        git = git.with_worktree(&path(other), HEAD, Some(on));
    }
    git
}

/// git as the sub-assembly's worktree `sub` sees it where no worktree is on the main's branch.
pub fn alone(yard: &Yard, sub: &Scratch) -> GitScenario {
    super::seen_from(yard, (sub, SUB), false, &[])
}

//! A sub-assembly started with `loft yard assembly start --parent <branch>:<task id>` in a worktree
//! of its own, beside the worktree of its main Assembly, which the git simulator lists on the
//! main's branch: the start, the starts it refuses, which write no file in either worktree, and
//! what a sub-assembly is refused once started.

mod refused;
mod returns;
mod start;

use std::process::Output;

use serde_json::Value;
use software_plant::GitScenario;

use super::parts::{ADD_A_BOOK, ADDED, main_building, plan, task};
use crate::common::Scratch;
use crate::common::yard::{HEAD, Yard, document, on_head};
use crate::yard::assembly::{SERVED, approve};

/// The branch of the main Assembly, the one a tree that holds the Reading List is on.
pub const MAIN: &str = "feature";

/// The branch of the sub-assembly Keep a shelf.
pub const SUB: &str = "feat/keep-a-shelf";

/// [`main_building`] with its plan approved: a task for each sub-assembly of its split, `shelf`
/// for Keep a shelf and `share` for Share it, and one of its own, `launch`.
pub fn main_planned() -> Yard {
    let yard = main_building();
    let tasks = [
        task("shelf", Some(1), &[ADDED]),
        task("share", Some(2), &[SERVED]),
        task("launch", None, &[ADD_A_BOOK]),
    ];
    let sent = yard.write("s1", &plan(&tasks).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "plan");
    yard
}

pub fn path(scratch: &Scratch) -> String {
    scratch.0.canonicalize().unwrap().display().to_string()
}

/// git as the worktree `tree` on `branch` sees it: cut from `feat/other`, with the main's worktree
/// listed on [`MAIN`] where `main` says, and each of `others` on its branch.
pub fn seen_from(
    yard: &Yard,
    (tree, branch): (&Scratch, &str),
    main: bool,
    others: &[(&Scratch, &str)],
) -> GitScenario {
    let mut git = on_head(branch).cut_from("feat/other");
    if main {
        git = git.with_worktree(&path(&yard.scratch), HEAD, Some(MAIN));
    }
    for (other, on) in others {
        git = git.with_worktree(&path(other), HEAD, Some(on));
    }
    git.with_worktree(&path(tree), HEAD, Some(branch))
}

/// `loft yard <args>` in `yard`, with git answering from `git`.
pub fn run(yard: &Yard, git: &GitScenario, args: &[&str]) -> Output {
    let mut all = vec!["yard"];
    all.extend_from_slice(args);
    all.extend_from_slice(&["--format", "json"]);
    (yard.scratch.command(Some(git), &yard.clock))
        .args(&all)
        .output()
        .unwrap()
}

/// `loft yard assembly start --parent <MAIN>:<task>` by session `s1` in the worktree `tree`,
/// with `extra` arguments and git answering from `git`: its exit status and document.
pub fn start(
    yard: &Yard,
    git: &GitScenario,
    (tree, task): (&Scratch, &str),
    extra: &[&str],
) -> (Option<i32>, Value) {
    let parent = format!("{MAIN}:{task}");
    let tree = path(tree);
    let mut args = vec!["assembly", "start", "--session", "s1", "--parent", &parent];
    args.extend_from_slice(&["--tree", &tree]);
    args.extend_from_slice(extra);
    let output = run(yard, git, &args);
    (output.status.code(), document("assembly-start", &output))
}

/// A read by session `s1` of the Yard Log in the worktree `tree`, with git answering from `git`.
pub fn read(yard: &Yard, git: &GitScenario, tree: &Scratch) -> Value {
    let tree = path(tree);
    let output = run(yard, git, &["read", "--session", "s1", "--tree", &tree]);
    document("read", &output)
}

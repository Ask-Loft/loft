//! A sub-assembly started with `loft yard assembly start --parent <branch>:<task id>` in a worktree
//! of its own, beside the worktree of its main Assembly, which the git simulator lists on the
//! main's branch: the start, the starts it refuses, which write no file in either worktree, what a
//! sub-assembly is refused once started, its part of the main's approved spec diff, which a
//! `spec-change` view of its own tree holds or not, and which waits while no commit of the main's
//! branch holds that spec diff's state root and follows the commit a rebase of the main rewrote,
//! the main's returns reaching it, a gap in its part raised in the main, the split feature
//! shipped, each of them following the base, and the split feature on the page.

mod accepted;
mod differs;
mod following;
mod gaps;
mod main_returns;
mod on_page;
mod refused;
mod returns;
mod rewritten;
mod shipping;
mod start;
mod taken;
mod unheld;
mod waits;

use std::fs;
use std::process::Output;

use serde_json::{Value, json};
use software_plant::GitScenario;
use software_plant::git::{BaseCall, Call};

use super::SHARE;
use super::parts::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, SHARE_A_LIST, main_building, main_specifying, plan, task,
};
use crate::common::base::COMMIT;
use crate::common::yard::{HEAD, Yard, document, on_head};
use crate::common::{Scratch, tree};
use crate::yard::assembly::{SERVED, approve, moving};

/// The branch of the main Assembly, the one a tree that holds the Reading List is on.
pub const MAIN: &str = "feature";

/// The branch of the sub-assembly Keep a shelf.
pub const SUB: &str = "feat/keep-a-shelf";

/// [`main_building`] with its plan approved: a task for each sub-assembly of its split, `shelf`
/// for Keep a shelf and `share` for Share it, and one of its own, `launch`.
pub fn main_planned() -> Yard {
    planned_main(main_building())
}

/// The main `yard` at Build with its plan approved, its tasks as [`main_planned`] gives them.
pub fn planned_main(yard: Yard) -> Yard {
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

/// `batch` written by session `s1` in the worktree `tree`, with `extra` arguments and git
/// answering from `git`: its exit status and document.
pub fn write_in(
    yard: &Yard,
    git: &GitScenario,
    tree: &Scratch,
    batch: &Value,
    extra: &[&str],
) -> (Option<i32>, Value) {
    let input = yard.scratch.home().join("batch.json");
    fs::write(&input, batch.to_string()).unwrap();
    let (input, tree) = (input.display().to_string(), path(tree));
    let mut args = vec![
        "write",
        "--session",
        "s1",
        "--tree",
        &tree,
        "--input",
        &input,
    ];
    args.extend_from_slice(extra);
    let output = run(yard, git, &args);
    (output.status.code(), document("write", &output))
}

/// The commit the sub-assembly's HEAD names, apart from the one the main pinned its spec diff at.
pub const SUB_HEAD: &str = "5ab05ab05ab05ab05ab05ab05ab05ab05ab05ab0";

/// The batch that records the `spec-change` view `view` at Specify.
pub fn viewed(view: &str) -> Value {
    json!([{"id": view, "kind": "loft", "stage": "specify", "view": "spec-change"}])
}

/// The commit of the main's branch that committed its `spec/` once the person approved its spec
/// diff, whose `spec/` holds the state root that spec diff was pinned at.
pub const PINNED: &str = "9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e9e";

/// The commit of the base onto which a branch was rebased.
pub const ONTO: &str = "6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a";

/// The commit a rebase of a branch made of its commit that holds an approved state, as of
/// [`PINNED`], whose `spec/` holds that state as well.
pub const REWRITTEN: &str = "6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b";

/// The brief of the sub-assembly in the worktree `sub` of `yard`'s main, with git answering from
/// `git`: its document.
pub fn sub_brief(yard: &Yard, git: &GitScenario, sub: &Scratch) -> Value {
    let tree = path(sub);
    let args = ["assembly", "brief", "--session", "s1", "--tree", &tree];
    document("assembly-brief", &run(yard, git, &args))
}

/// The state root at which the main Assembly of `yard` last pinned its approved spec diff.
pub fn pinned_root(yard: &Yard) -> String {
    let assembly = &yard.read("s1", &[])["yardLog"]["assembly"];
    let pins = assembly["pins"].as_array().unwrap();
    pins.last().unwrap()["stateRoot"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The file under `spec/` that each commit of [`committing_spec`] changes.
const SPEC_FILE: &str = "spec/loftspec.yaml";

/// `git` in which the branch checked out, which left its base at `merge_base`, holds `commits`
/// since, oldest first, each changing a file under `spec/`.
pub fn committing_spec(git: GitScenario, merge_base: &str, commits: &[&str]) -> GitScenario {
    let made: Vec<_> = (commits.iter())
        .map(|commit| following::made(commit, "Commit the specification", &[SPEC_FILE]))
        .collect();
    git.logging(&format!("{merge_base}..HEAD"), &made)
}

/// What git says where it fails a call of the base, such as one for a merge base.
pub const UNREADABLE: &str = "fatal: unable to read the commit graph";

/// `git` failing every `call` of the base, saying [`UNREADABLE`].
pub fn base_failing(git: GitScenario, call: BaseCall) -> GitScenario {
    git.failing(Call::Base(call), 128, &format!("{UNREADABLE}\n"))
}

/// `git` failing to give any merge base, saying [`UNREADABLE`].
pub fn merge_base_failing(git: GitScenario) -> GitScenario {
    base_failing(git, BaseCall::MergeBase)
}

/// `git` failing to give a branch's merge base with the base `develop` as it last fetched it, the
/// one the main's branch is searched from, saying [`UNREADABLE`], while it gives every other merge
/// base, such as those the sub-assembly's own view reads.
pub fn fetched_merge_base_failing(git: GitScenario) -> GitScenario {
    let failure = format!("{UNREADABLE}\n");
    let merge_base = Call::Base(BaseCall::MergeBase);
    git.failing_for(merge_base, "refs/heads/develop", 128, &failure)
}

/// `git` stopped in a rebase of `branch` onto [`ONTO`], the base `develop` now, before it replayed
/// `commit`, the branch's commit of `spec/`: git's HEAD holds none of the branch's commits since.
pub fn rebase_stopped(git: GitScenario, branch: &str, commit: &str) -> GitScenario {
    let git = committing_spec(git.base("refs/heads/develop", ONTO), ONTO, &[]);
    let head_name = format!("refs/heads/{branch}");
    git.rebasing(commit, &head_name).onto(ONTO, commit)
}

/// Words that say why git cannot search a branch.
pub type Why = &'static [&'static str];

/// `git` in each way git cannot search the branch `branch`, whose commit of `spec/` is `commit`,
/// with the words that say why: where git gives it no merge base with its base `develop` as it last
/// fetched it, where it fails to give one, and where a rebase of it is stopped before it replayed
/// `commit` ([`rebase_stopped`]).
pub fn unsearchable(git: &GitScenario, branch: &str, commit: &str) -> [(GitScenario, Why); 3] {
    [
        (
            git.clone().unrelated("refs/heads/develop"),
            &["git gives the branch no merge base with its base `develop` as it last fetched it"],
        ),
        (
            merge_base_failing(git.clone()),
            &[
                "git could not give the branch's merge base with its base `develop`: ",
                UNREADABLE,
            ],
        ),
        (
            rebase_stopped(git.clone(), branch, commit),
            &[
                "a rebase is stopped in its worktree, and the branch's commits are searched once \
                 it ends",
            ],
        ),
    ]
}

/// `git` in which the branch checked out, which left its base at `merge_base`, holds since only
/// the merge commit `merge`, of which git's log lists no file.
pub fn merged_since(git: GitScenario, merge_base: &str, merge: &str) -> GitScenario {
    let made = following::made(merge, "Merge branch 'develop' into feat/shelf", &[]);
    git.logging(&format!("{merge_base}..HEAD"), &[made])
}

/// git as the sub-assembly's worktree `sub` sees it beside `yard`'s main: its HEAD is
/// [`SUB_HEAD`], its base `develop`, which tracks no remote and so is the base as git last fetched
/// it, holds `spec/` as `based` now holds it, and the branch holds since [`PINNED`], which holds
/// the main's `spec/` as it now is.
pub fn sub_git(yard: &Yard, sub: &Scratch, based: &Scratch) -> GitScenario {
    sub_git_on(yard, (sub, SUB), based)
}

/// [`sub_git`], for the sub-assembly's worktree `sub` on `branch`.
pub fn sub_git_on(yard: &Yard, (sub, branch): (&Scratch, &str), based: &Scratch) -> GitScenario {
    let git = seen_from(yard, (sub, branch), true, &[])
        .base("HEAD", SUB_HEAD)
        .base("develop", COMMIT)
        .base("refs/heads/develop", COMMIT)
        .base("pinned", PINNED);
    let git = committing_spec(git, COMMIT, &[PINNED]);
    let git = holding(git, ("develop", based), 0x1000);
    holding(git, ("pinned", &yard.scratch), 0x2000)
}

/// `git` whose commit for `revision` holds each file of `spec/` as it now is under `scratch`, each
/// stored as an object of its own, numbered from `first`.
pub fn holding(
    mut git: GitScenario,
    (revision, scratch): (&str, &Scratch),
    first: usize,
) -> GitScenario {
    for (number, (path, bytes)) in tree(&scratch.0).iter().enumerate() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let object = format!("{:040x}", first + number);
        git = git.file_at(revision, &path.to_string(), &object, &text);
    }
    git
}

/// The sub-assembly Keep a shelf started from `yard`'s main in a worktree cut from its base
/// `develop`, which holds the Reading List as `shipped` leaves it, with git as that worktree sees
/// it ([`sub_git`]).
pub fn sub_started(yard: &Yard, shipped: impl Fn(&Scratch)) -> (Scratch, GitScenario) {
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    shipped(&based);
    shipped(&sub);
    let git = sub_git(yard, &sub, &based);
    let (code, started) = start(yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    (sub, git)
}

/// The criterion of Add a book that a spec diff removes.
pub const UNTITLED: &str = "00000000-0000-4000-8000-00000000002a";
/// The criterion of Add a book that a spec diff adds in its place.
pub const TWICE: &str = "00000000-0000-4000-8000-0000000000f1";
/// The criterion of Add a book no spec diff touches.
pub const IN_ORDER: &str = "00000000-0000-4000-8000-00000000002c";

/// Changes the criterion [`ADDED`] of Add a book to end as `ending`.
pub fn added_ending(scratch: &Scratch, ending: &str) {
    scratch.edit(ADD_A_BOOK_FILE, "appears on the shelf.", ending);
}

/// Changes [`ADDED`] as the main's approved spec diff changes it.
pub fn at_once(scratch: &Scratch) {
    added_ending(scratch, "appears on the shelf at once.");
}

/// Removes [`UNTITLED`], or replaces it with [`TWICE`] where `twice` says, and formats the tree,
/// which retires the label of [`UNTITLED`].
pub fn untitled_gone(scratch: &Scratch, twice: bool) {
    let untitled = format!(
        "      - key: {UNTITLED}\n        name: \"A book added without a title is refused with an \
         error naming the title.\"\n"
    );
    let replaced = if twice {
        format!("      - key: {TWICE}\n        name: \"A book added twice appears once.\"\n")
    } else {
        String::new()
    };
    scratch.edit(ADD_A_BOOK_FILE, &untitled, &replaced);
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

/// What the main's spec diff of three ways does to Add a book, which is Keep a shelf's part: it
/// changes [`ADDED`], removes [`UNTITLED`] and adds [`TWICE`].
pub fn keep_a_shelf(scratch: &Scratch) {
    at_once(scratch);
    untitled_gone(scratch, true);
}

/// Changes [`SERVED`], the criterion of Share a list, as the main's spec diff of three ways does
/// for Share it.
pub fn share_it(scratch: &Scratch) {
    scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
}

/// A main whose approved spec diff gives Keep a shelf a criterion of Add a book changed, one
/// removed and one added ([`keep_a_shelf`]), and Share it a criterion changed ([`share_it`]).
pub fn main_three_ways() -> Yard {
    let change = |scratch: &Scratch| {
        keep_a_shelf(scratch);
        share_it(scratch);
    };
    main_with(
        change,
        (&[ADD_A_BOOK], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK], &[SERVED]),
    )
}

/// [`main_specifying`] whose spec diff, made by `change`, the person approved with the answer that
/// names `first` under the first aim and `second` under the second, its agent at Build with its
/// plan approved: a task `shelf` for Keep a shelf serving `serves.0`, and one `share` for Share it
/// serving `serves.1`.
pub fn main_with(
    change: impl FnOnce(&Scratch),
    (first, second): (&[&str], &[&str]),
    serves: (&[&str], &[&str]),
) -> Yard {
    let yard = main_specifying();
    change(&yard.scratch);
    let batch = json!([
        {"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"},
        {"id": "spec", "kind": "approval", "stage": "specify", "title": "spec",
         "gate": "spec-approved",
         "answers": [{"to": 1, "metBy": first}, {"to": 2, "metBy": second}]}
    ]);
    let sent = yard.write("s1", &batch.to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    let tasks = [
        task("shelf", Some(1), serves.0),
        task("share", Some(2), serves.1),
    ];
    let sent = yard.write("s1", &plan(&tasks).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "plan");
    yard
}

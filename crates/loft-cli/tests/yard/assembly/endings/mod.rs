//! How an Assembly ends a cycle or ends for good: sent back to an earlier station, shipped
//! through its pull request or by a merge the base branch shows, dropped for the person's reason,
//! and kept from the base branch once dropped.

mod back;
mod check;
mod drop;
mod idle;
mod labels;
mod refused;
mod runs;
mod seen;
mod ship;
mod taken;
mod under_lock;

use std::process::Output;

use serde_json::Value;
use software_plant::{Clock, GitScenario};

use super::{approve, commit, gated, moving, planned, prove, specified, specifying};
use crate::common::EPOCH;
use crate::common::served::{Served, log_of};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document, on_head};

/// An Assembly whose spec the person approved, at Build.
pub fn building() -> Yard {
    let yard = specifying(Yard::with_spec());
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    yard
}

/// An Assembly at QA that declares no check, its plan approved.
pub fn at_qa() -> Yard {
    let yard = planned(Yard::with_spec());
    let moved = yard.write("s1", &moving("build", "qa"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// An Assembly whose ship request, `ship-request`, the person approved, its agent at Ship.
pub fn approved_to_ship() -> Yard {
    let yard = at_qa();
    prove(&yard);
    let request = gated("ship-request", "ship", "ship-approved");
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "ship-request");
    let moved = yard.write("s1", &moving("qa", "ship"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    yard
}

/// Runs `loft yard assembly pr` as session `s1`'s main agent for pull request 7 in `state`, with
/// `extra` arguments, and with the commit pushed where it is open and they give none.
pub fn pr(yard: &Yard, state: &str, extra: &[&str]) -> (Output, Value) {
    let mut args = vec!["--number", "7", "--state", state];
    args.extend_from_slice(&["--url", "https://forge.example/shelf/pull/7"]);
    if state == "open" && !extra.contains(&"--commit") {
        args.extend_from_slice(&["--commit", "c7c7c7c"]);
    }
    args.extend_from_slice(extra);
    recorded(yard, &args)
}

/// Runs `loft yard assembly pr` as session `s1`'s main agent with `args`.
pub fn recorded(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let all = [&["assembly", "pr", "--session", "s1"], args].concat();
    let output = yard.run(&all);
    let recorded = document("assembly-pr", &output);
    (output, recorded)
}

/// Runs `loft yard assembly back` as session `s1`'s main agent with `args`.
pub fn back(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let all = [&["assembly", "back", "--session", "s1"], args].concat();
    let output = yard.run(&all);
    let document = document("assembly-back", &output);
    (output, document)
}

/// Closes the Yard Log of `yard` as session `s1`'s main agent, after asserting that it was closed.
pub fn closed(yard: &Yard) {
    let output = yard.run(&["close", "--session", "s1"]);
    let closed = document("close", &output);
    assert_eq!(closed["outcome"], "closed", "{closed}");
}

/// Runs `loft yard close` as session `s1`'s main agent with `--drop` and `extra` arguments.
pub fn dropped(yard: &Yard, extra: &[&str]) -> (Output, Value) {
    let mut args = vec!["close", "--session", "s1", "--drop"];
    args.extend_from_slice(extra);
    let output = yard.run(&args);
    let closed = document("close", &output);
    (output, closed)
}

/// A note the agent writes at Ship.
pub const NOTE: &str = r#"[{"id":"pushed","kind":"note","stage":"ship","markdown":"Pushed."}]"#;

/// Records a publish in the Yard Log of `branch` from the tree of `yard`, after asserting that it
/// was recorded.
pub fn published(yard: &Yard, branch: &str) {
    let (output, recorded) = publish(yard, branch);
    assert_eq!(output.status.code(), Some(0), "{recorded}");
}

/// Records a publish as [`published`] does, 4,000 seconds after the epoch the Assembly was made at,
/// and gives the page's read of the Yard Log of `branch` after it.
pub fn published_later(yard: &mut Yard, branch: &str) -> Value {
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(yard, branch);
    page_read(yard, branch)
}

/// The branch `yard` is on.
pub fn branch_of(yard: &Yard) -> String {
    yard.read("s1", &[])["branch"].as_str().unwrap().to_owned()
}

/// Where the Assembly in `yard` is merged: its branch and its base branch, with its Yard Log's
/// key, its root relative to the tree and that root's text.
pub struct Paths {
    pub branch: String,
    pub base: String,
    pub key: String,
    pub root: String,
    text: String,
}

pub fn paths(yard: &Yard) -> Paths {
    let read = yard.read("s1", &[]);
    let branch = read["branch"].as_str().unwrap().to_owned();
    let (root, text) = yard.root_of(&branch);
    let given = |field: &str| read["yardLog"][field].as_str().unwrap().to_owned();
    Paths {
        base: given("base"),
        key: given("key"),
        branch,
        root,
        text,
    }
}

/// `git` as it is once the base branch holds the Yard Log at `paths`, which `commit`, made at `at`
/// seconds since the epoch, brought to it, as a merge that brings `.yard/` in does.
pub fn merging(git: GitScenario, paths: &Paths, commit: &str, at: u64) -> GitScenario {
    git.holding(&paths.base, &paths.root, &paths.text).bringing(
        &paths.base,
        &paths.root,
        &paths.key,
        (commit, at),
    )
}

/// Makes the base branch of the Assembly in `yard` hold its Yard Log, which `commit`, made at
/// `at` seconds since the epoch, added to it.
pub fn merged_by(yard: &mut Yard, commit: &str, at: u64) {
    let paths = paths(yard);
    yard.git = merging(yard.git.clone(), &paths, commit, at);
}

/// The commit that the Assembly's branch was cut from.
pub const CUT: &str = "d0d0d0d";

/// `git` as it is once the base branch took over, unchanged, the Assembly's own commit `own`, made
/// at `at` seconds since the epoch, that brought in its Yard Log: Yard Log reached both the base
/// branch and `head`, the Assembly's head as the command names it, through `own`, and the newest
/// commit both hold is `took`, at the tip of each. `took` descends from `own`, and that from
/// [`CUT`]. The Assembly's branch, where `git` has it, holds its Yard Log.
pub fn taken_over(
    git: GitScenario,
    paths: &Paths,
    own: (&str, u64),
    head: &str,
    took: &str,
) -> GitScenario {
    let git = merging(git, paths, own.0, own.1)
        .holding(&paths.branch, &paths.root, &paths.text)
        .bringing(head, &paths.root, &paths.key, own)
        .descending(took, &[own.0]);
    git.descending(own.0, &[CUT])
        .descending(CUT, &[])
        .at_tip(&paths.base, took)
        .at_tip(head, took)
}

/// Makes the base branch of the Assembly in `yard` take over, unchanged, the Assembly's own
/// commit `own` that brought in its Yard Log, with its time; the newest commit that the base
/// branch and the Assembly's branch both hold is `took`.
pub fn fast_forwarded(yard: &mut Yard, own: (&str, u64), took: &str) {
    let paths = paths(yard);
    yard.git = taken_over(yard.git.clone(), &paths, own, &paths.branch, took);
}

/// Moves the tree of `yard` onto the base branch of the Assembly at `paths`, its tip `merge`, the
/// commit made at `at` seconds since the epoch that added the Assembly's Yard Log to it.
pub fn on_its_base(yard: &mut Yard, paths: &Paths, merge: &str, at: u64) {
    yard.git = merging(on_head(&paths.base), paths, merge, at);
    commit(yard, merge, at, "merge", "README.md");
}

/// Makes the base branch of the Assembly in `yard` hold its Yard Log, merged at the epoch the
/// Assembly was made at.
pub fn merged_into_base(yard: &mut Yard) {
    merged_by(yard, "2e2e2e2", EPOCH);
}

/// Reads Yard Log as session `s1`'s main agent, `seconds` after the epoch the Assembly was made
/// at.
pub fn read_at(yard: &mut Yard, seconds: u64) -> Value {
    yard.clock = Clock::fixed(EPOCH + seconds);
    yard.read("s1", &[])
}

/// Asserts that `refused` refuses a change since the Assembly is shipped.
pub fn says_shipped(refused: &Value) {
    assert_eq!(refused["outcome"], "refused", "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("the Assembly is shipped"), "{message}");
}

/// Asserts that the Yard Log of `yard`, closed before ship approval, refuses a pull request in any
/// state, changing no file, and names no later record that it would take.
pub fn takes_no_pull_request(yard: &Yard) {
    let merge = ["--merge-commit", "m5m5m5m"];
    for (state, extra) in [("open", &[][..]), ("closed", &[]), ("merged", &merge)] {
        let message = closed_refusal(yard, state, extra);
        assert!(message.contains("takes no pull request"), "{message}");
        assert!(!message.contains("once it is merged"), "{message}");
    }
}

/// What the closed Yard Log of `yard` says as it refuses the pull request [`pr`] records in `state`
/// with `extra` arguments, after asserting that it does and changes no file.
pub fn closed_refusal(yard: &Yard, state: &str, extra: &[&str]) -> String {
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = pr(yard, state, extra);
    assert_eq!(output.status.code(), Some(1), "{state}");
    assert_eq!(refused["errors"][0]["kind"], "closed", "{state}: {refused}");
    let kept = snapshot(&yard.scratch.0) == before;
    assert!(kept, "{state}: a file changed");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    message.to_owned()
}

/// The last cycle of the Assembly a read gives.
pub fn last_cycle(read: &Value) -> &Value {
    let cycles = read["yardLog"]["assembly"]["cycles"].as_array().unwrap();
    cycles.last().unwrap()
}

/// The page's read of the Yard Log of `branch` in the tree of `yard`, served as `yard` is now.
pub fn page_read(yard: &Yard, branch: &str) -> Value {
    let dir = yard.scratch.0.display().to_string();
    let served = Served::start(yard, &["--tree", &dir]);
    log_of(yard, &served, branch)
}

/// Records a publish in the Yard Log of `branch` as session `s2`'s main agent, from the tree of
/// `yard`.
pub fn publish(yard: &Yard, branch: &str) -> (Output, Value) {
    let output = yard.run(&["published", "--branch", branch, "--session", "s2"]);
    let recorded = document("published", &output);
    (output, recorded)
}

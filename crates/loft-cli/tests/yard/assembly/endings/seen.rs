//! A merge Yard Client sees on the base branch: once the base branch holds an Assembly's Yard Log
//! and its merge is not recorded, the command or the page's read that opens it, in a worktree on
//! the Assembly's branch or its base, records the merge as git gives it, ends the cycle as merged
//! and closes Yard Log, so that the Assembly's figures stop at the merge.

use serde_json::Value;
use software_plant::{Clock, GitScenario};

use super::{approved_to_ship, pr};
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document, on_head};
use crate::yard::assembly::STARTED;

/// A note the agent writes at Ship.
const NOTE: &str = r#"[{"id":"pushed","kind":"note","stage":"ship","markdown":"Pushed."}]"#;

/// Where the Assembly in `yard` is merged: its branch, its base branch and the root of its Yard
/// Log, relative to the tree.
struct Paths {
    branch: String,
    base: String,
    root: String,
}

fn paths(yard: &Yard) -> Paths {
    let read = yard.read("s1", &[]);
    let branch = read["branch"].as_str().unwrap().to_owned();
    Paths {
        root: format!(".yard/{branch}/yardlog.yaml"),
        base: read["yardLog"]["base"].as_str().unwrap().to_owned(),
        branch,
    }
}

/// `git` as it is once the base branch holds the Yard Log at `paths`, which `commit`, made at `at`
/// seconds since the epoch, added to it.
fn merging(git: GitScenario, paths: &Paths, commit: &str, at: u64) -> GitScenario {
    git.holding(&paths.base, &paths.root, "2222222").adding(
        &paths.base,
        &paths.root,
        &[(commit.to_owned(), at)],
    )
}

/// Makes the base branch of the Assembly in `yard` hold its Yard Log, which `commit`, made at
/// `at` seconds since the epoch, added to it.
fn merged_by(yard: &mut Yard, commit: &str, at: u64) {
    let paths = paths(yard);
    yard.git = merging(yard.git.clone(), &paths, commit, at);
}

/// Reads Yard Log as session `s1`'s main agent, `seconds` after the epoch the Assembly was made
/// at.
fn read_at(yard: &mut Yard, seconds: u64) -> Value {
    yard.clock = Clock::fixed(EPOCH + seconds);
    yard.read("s1", &[])
}

/// The last cycle of the Assembly a read gives.
fn last_cycle(read: &Value) -> &Value {
    let cycles = read["yardLog"]["assembly"]["cycles"].as_array().unwrap();
    cycles.last().unwrap()
}

/// The page's read of the Yard Log of `branch` in the tree of `yard`, served as `yard` is now.
fn page_read(yard: &Yard, branch: &str) -> Value {
    let dir = yard.scratch.0.display().to_string();
    let served = Served::start(yard, &["--tree", &dir]);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let read = served.get(&format!("/api/log?tree={tree}&branch={branch}"));
    assert_eq!(read.status, 200, "{}", read.json());
    read.json()
}

#[test]
fn a_read_records_the_merge_commit_that_brought_yard_log_into_the_base_branch() {
    let mut yard = approved_to_ship();
    merged_by(&mut yard, "5e5e5e5", EPOCH + 3_600);
    let read = read_at(&mut yard, 7_200);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{read}");
    let merged = &assembly["merged"];
    assert_eq!(merged["commit"], "5e5e5e5", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T01:00:00Z");
    assert_eq!(merged["source"], "base");
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    let ship = last_cycle(&read);
    assert_eq!(ship["station"], "ship");
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert_eq!(ship["end"]["head"], STARTED);
    assert_eq!(ship["atWork"], 3_600, "{ship}");
    let later = read_at(&mut yard, 90_000);
    assert_eq!(
        last_cycle(&later)["atWork"],
        3_600,
        "the figures stop at the merge"
    );
    assert_eq!(
        later["revision"], read["revision"],
        "the merge is recorded once"
    );
}

#[test]
fn a_branch_the_base_took_over_unchanged_records_the_commit_checked_out_at_the_last_change() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    merged_by(&mut yard, "c0c0c0c", EPOCH - 100);
    let read = read_at(&mut yard, 5_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z");
    assert_eq!(merged["source"], "base");
    assert_eq!(last_cycle(&read)["atWork"], 600);
}

#[test]
fn an_assembly_whose_agent_closed_yard_log_before_the_merge_reads_as_shipped_keeping_the_close() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.clock = Clock::fixed(EPOCH + 300);
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    yard.git = yard
        .git
        .clone()
        .holding(&paths.base, &paths.root, "2222222");
    let held = read_at(&mut yard, 1_000);
    assert_eq!(held["yardLog"]["assembly"]["state"], "shipped", "{held}");
    assert_eq!(held["yardLog"]["closedBy"], "agent");
    yard.git = merging(yard.git.clone(), &paths, "6e6e6e6", EPOCH + 900);
    let read = read_at(&mut yard, 2_000);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped");
    assert_eq!(
        read["yardLog"]["closedBy"], "agent",
        "the agent's close is kept"
    );
    assert_eq!(read["yardLog"]["closed"], held["yardLog"]["closed"]);
    assert_eq!(assembly["merged"]["commit"], "6e6e6e6", "{assembly}");
    assert_eq!(assembly["merged"]["source"], "base");
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert_eq!(ship["atWork"], 900);
}

#[test]
fn an_assembly_whose_pull_request_is_recorded_open_records_no_merge_and_its_figures_stop() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 100);
    let (output, opened) = pr(&yard, "open", &[]);
    assert!(output.status.success(), "{opened}");
    merged_by(&mut yard, "7e7e7e7", EPOCH + 500);
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let before = snapshot(&yard.scratch.0);
    let read = yard.read("s1", &[]);
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("merged").is_none(), "{assembly}");
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    let ship = last_cycle(&read);
    assert!(ship.get("end").is_none(), "{ship}");
    assert_eq!(ship["atWork"], 100, "the cycle runs to the last change");
    let later = read_at(&mut yard, 9_000);
    assert_eq!(last_cycle(&later)["atWork"], 100);
}

#[test]
fn the_page_s_read_from_a_tree_on_neither_branch_records_no_merge() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.git = merging(on_head("feat/other"), &paths, "8e8e8e8", EPOCH + 500);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let before = snapshot(&yard.scratch.0);
    let read = page_read(&yard, &paths.branch);
    assert_eq!(read["inherited"], true);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("merged").is_none(), "{assembly}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn the_page_s_read_from_a_tree_on_the_base_branch_records_the_merge_with_no_head() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.git = merging(on_head(&paths.base), &paths, "9e9e9e9", EPOCH + 1_200);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let read = page_read(&yard, &paths.branch);
    assert_eq!(read["inherited"], true);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["merged"]["commit"], "9e9e9e9", "{assembly}");
    assert_eq!(assembly["merged"]["source"], "base");
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert!(ship["end"].get("head").is_none(), "{ship}");
    assert_eq!(ship["end"]["commits"], serde_json::json!([]));
    assert_eq!(ship["atWork"], 1_200);
}

#[test]
fn a_publish_recorded_from_the_base_branch_records_the_merge_first() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.git = merging(on_head(&paths.base), &paths, "4e4e4e4", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let args = ["published", "--branch", &paths.branch, "--session", "s2"];
    let output = yard.run(&args);
    let recorded = document("published", &output);
    assert_eq!(output.status.code(), Some(0), "{recorded}");
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "4e4e4e4", "{merged}");
    assert_eq!(merged["act"]["by"]["session"], "s2", "{merged}");
    assert_eq!(read["yardLog"]["assembly"]["published"], true);
    assert_eq!(last_cycle(&read)["atWork"], 700);
}

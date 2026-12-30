//! A merge Yard Client sees on the base branch: once the base branch holds an Assembly's Yard Log
//! and its merge is not recorded, the command or the page's read that opens it in the Assembly's
//! own worktree, or a publish recorded from its base branch's, records the merge as git gives it,
//! ends the cycle as merged and closes Yard Log, so that the Assembly's figures stop at the merge.
//! Any other worktree reads the Assembly as shipped and writes nothing.

use serde_json::json;
use software_plant::{Clock, GitScenario};

use super::{
    approved_to_ship, at_qa, last_cycle, merged_by, merging, on_its_base, page_read, paths, pr,
    publish, read_at,
};
use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard, block, closed, cut_and_merged, document, on_head};
use crate::yard::assembly::{STARTED, commit, start};

/// A note the agent writes at Ship.
const NOTE: &str = r#"[{"id":"pushed","kind":"note","stage":"ship","markdown":"Pushed."}]"#;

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
fn the_cycle_a_seen_merge_ends_records_the_head_and_the_commits_made_in_it() {
    let mut yard = approved_to_ship();
    let pushed = "7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a";
    commit(
        &mut yard,
        pushed,
        EPOCH + 60,
        "Note the release",
        "NOTES.md",
    );
    merged_by(&mut yard, "5e5e5e5", EPOCH + 3_600);
    let read = read_at(&mut yard, 7_200);
    let end = &last_cycle(&read)["end"];
    assert_eq!(end["how"], "merged", "{end}");
    assert_eq!(end["head"], pushed);
    let commits = end["commits"].as_array().unwrap();
    assert_eq!(commits.len(), 1, "{end}");
    assert_eq!(commits[0]["hash"], pushed);
    assert_eq!(commits[0]["subject"], "Note the release");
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
fn another_yard_log_that_the_base_branch_holds_at_the_assembly_s_path_does_not_ship_it() {
    let mut yard = approved_to_ship();
    // An earlier branch of the same name was merged, and left its Yard Log at the same path.
    let earlier = paths(&approved_to_ship());
    let ours = paths(&yard);
    assert_eq!(earlier.root, ours.root);
    yard.git = merging(yard.git.clone(), &earlier, "1e1e1e1", EPOCH + 100);
    yard.clock = Clock::fixed(EPOCH + 900);
    let before = snapshot(&yard.scratch.0);
    let read = yard.read("s1", &[]);
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "ship", "{assembly}");
    assert_ne!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(read["yardLog"]["closedBy"], "open");
    // Its own merge ships it, though the earlier one came first.
    yard.git = merging(yard.git.clone(), &ours, "5e5e5e5", EPOCH + 3_600);
    let read = read_at(&mut yard, 7_200);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "5e5e5e5", "{assembly}");
}

#[test]
fn a_branch_cut_from_the_assembly_s_and_merged_first_does_not_ship_it() {
    let mut yard = approved_to_ship();
    let ours = paths(&yard);
    let merged = merging(yard.git.clone(), &ours, "5e5e5e5", EPOCH + 100);
    yard.git = cut_and_merged(merged, &ours.base, (&ours.branch, STARTED), "5e5e5e5");
    yard.clock = Clock::fixed(EPOCH + 900);
    let before = snapshot(&yard.scratch.0);
    for read in [yard.read("s1", &[]), page_read(&yard, &ours.branch)] {
        let assembly = &read["yardLog"]["assembly"];
        assert_ne!(assembly["state"], "shipped", "{assembly}");
        assert_eq!(assembly["merged"], json!(null), "{assembly}");
        assert_eq!(read["yardLog"]["closedBy"], "open");
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
}

#[test]
fn the_merge_of_the_assembly_s_own_branch_is_recorded_where_one_cut_from_it_was_merged_first() {
    // A merge commit has the branch's own commit as its second parent, and a squash has none.
    for parents in [["5e5e5e5", STARTED].as_slice(), &["5e5e5e5"]] {
        let mut yard = approved_to_ship();
        let ours = paths(&yard);
        let first = merging(yard.git.clone(), &ours, "5e5e5e5", EPOCH + 100);
        let git = cut_and_merged(first, &ours.base, (&ours.branch, STARTED), "5e5e5e5");
        let git = git.descending("6e6e6e6", parents);
        let git = git.changing("6e6e6e6", EPOCH + 3_600, &[&ours.root]);
        yard.git = git.at_tip(&ours.base, "6e6e6e6");
        let read = read_at(&mut yard, 7_200);
        let assembly = &read["yardLog"]["assembly"];
        assert_eq!(assembly["state"], "shipped", "{parents:?}: {assembly}");
        let merged = &assembly["merged"];
        assert_eq!(merged["commit"], "6e6e6e6", "{parents:?}: {merged}");
        assert_eq!(merged["mergedAt"], "2026-01-01T01:00:00Z", "{parents:?}");
        assert_eq!(last_cycle(&read)["atWork"], 3_600, "{parents:?}");
    }
}

#[test]
fn an_assembly_whose_agent_closed_yard_log_before_the_merge_reads_as_shipped_keeping_the_close() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 300);
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    let closed = yard.read("s1", &[]);
    assert_eq!(closed["yardLog"]["closedBy"], "agent");
    merged_by(&mut yard, "6e6e6e6", EPOCH + 900);
    let read = read_at(&mut yard, 2_000);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped");
    assert_eq!(
        read["yardLog"]["closedBy"], "agent",
        "the agent's close is kept"
    );
    assert_eq!(read["yardLog"]["closed"], closed["yardLog"]["closed"]);
    assert_eq!(assembly["merged"]["commit"], "6e6e6e6", "{assembly}");
    assert_eq!(assembly["merged"]["source"], "base");
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert_eq!(ship["atWork"], 900);
}

#[test]
fn an_assembly_closed_before_a_merge_no_command_recorded_yet_gives_no_brief() {
    let mut yard = approved_to_ship();
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    merged_by(&mut yard, "6e6e6e6", EPOCH + 900);
    let output = yard.run(&["assembly", "brief", "--session", "s1"]);
    let briefed = document("assembly-brief", &output);
    assert_eq!(output.status.code(), Some(0), "{briefed}");
    assert_eq!(briefed["outcome"], "none", "{briefed}");
    let note = briefed["note"].as_str().unwrap();
    assert!(note.contains("shipped"), "{note}");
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
fn the_page_s_read_from_the_assembly_s_own_worktree_records_the_merge() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    merged_by(&mut yard, "3e3e3e3", EPOCH + 800);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let read = page_read(&yard, &paths.branch);
    assert_eq!(read["inherited"], false);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["merged"]["commit"], "3e3e3e3", "{assembly}");
    assert_eq!(assembly["merged"]["source"], "base");
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    assert_eq!(last_cycle(&read)["atWork"], 800);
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
fn the_page_s_read_from_a_tree_on_the_base_branch_records_no_merge_and_needs_no_person() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.clock = Clock::fixed(EPOCH + 250);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    // Git names no person in the tree on the base branch, which a write would need.
    let unnamed = GitScenario::clean_on(&paths.base).committed("9e9e9e9", &[]);
    yard.git = merging(unnamed, &paths, "9e9e9e9", EPOCH + 1_200);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let before = snapshot(&yard.scratch.0);
    let read = page_read(&yard, &paths.branch);
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert_eq!(read["inherited"], true);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("merged").is_none(), "{assembly}");
    let ship = last_cycle(&read);
    assert!(ship.get("end").is_none(), "{ship}");
    assert_eq!(ship["atWork"], 250, "the cycle runs to the last change");
}

#[test]
fn a_pull_request_recorded_as_merged_once_the_base_holds_yard_log_takes_the_place_of_its_merge() {
    let mut yard = approved_to_ship();
    merged_by(&mut yard, "5e5e5e5", EPOCH + 3_600);
    yard.clock = Clock::fixed(EPOCH + 7_200);
    let (output, recorded) = pr(&yard, "merged", &["--merge-commit", "abcdef1"]);
    assert!(output.status.success(), "{recorded}");
    let read = yard.read("s1", &[]);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "abcdef1", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T01:00:00Z", "{merged}");
    assert_eq!(merged["source"], "forge");
    assert_eq!(read["yardLog"]["closedBy"], "merge");
    assert_eq!(last_cycle(&read)["atWork"], 3_600);
}

#[test]
fn a_pull_request_in_any_state_recorded_in_yard_log_closed_before_ship_approval_is_refused_once_the_base_holds_it()
 {
    let mut yard = at_qa();
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    merged_by(&mut yard, "6e6e6e6", EPOCH + 900);
    let read = read_at(&mut yard, 2_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["source"], "base", "{read}");
    let before = snapshot(&yard.scratch.0);
    let merge = ["--merge-commit", "m5m5m5m"];
    for (state, extra) in [("open", &[][..]), ("closed", &[]), ("merged", &merge)] {
        let (output, refused) = pr(&yard, state, extra);
        assert_eq!(output.status.code(), Some(1), "{state}");
        assert_eq!(refused["errors"][0]["kind"], "closed", "{state}: {refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("takes no pull request"),
            "{state}: {message}"
        );
        assert!(
            snapshot(&yard.scratch.0) == before,
            "{state}: a file changed"
        );
    }
}

#[test]
fn the_page_s_read_from_the_assembly_s_own_worktree_where_git_names_no_person_leaves_the_merge_for_later()
 {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    let unnamed = GitScenario::clean_on(&paths.branch).base("HEAD", STARTED);
    yard.git = merging(unnamed, &paths, "3e3e3e3", EPOCH + 800);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let before = snapshot(&yard.scratch.0);
    let read = page_read(&yard, &paths.branch);
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert!(assembly.get("merged").is_none(), "{assembly}");
    // An agent's command names who records it.
    let later = read_at(&mut yard, 5_000);
    assert_eq!(later["yardLog"]["assembly"]["merged"]["commit"], "3e3e3e3");
}

/// Records a publish in the Yard Log of `branch` from the tree of `yard`, after asserting that it
/// was recorded.
fn published(yard: &Yard, branch: &str) {
    let (output, recorded) = publish(yard, branch);
    assert_eq!(output.status.code(), Some(0), "{recorded}");
}

#[test]
fn a_publish_from_the_base_branch_after_a_fast_forward_records_the_commit_that_added_yard_log() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    yard.git = merging(on_head(&paths.base), &paths, "c0c0c0c", EPOCH - 100);
    // Other work lands on the base branch after the fast-forward.
    let later = "ba5eba5eba5eba5eba5eba5eba5eba5eba5eba5e";
    commit(&mut yard, later, 1_767_229_000, "later work", "README.md");
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "c0c0c0c", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z");
}

#[test]
fn a_publish_on_the_local_branch_that_stands_for_a_remote_base_records_the_merge() {
    let mut yard = Yard::with_spec();
    commit(&mut yard, STARTED, 1_700_000_000, "start", "README.md");
    let (output, started) = start(&yard, &["--base", "origin/develop"]);
    assert!(output.status.success(), "{started}");
    let paths = paths(&yard);
    let develop = on_head("develop")
        .with_config("remote.origin.url", "https://example.com/shelf.git")
        .tracking("develop", "origin/develop");
    yard.git = merging(develop, &paths, "4e4e4e4", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["published"], true, "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "4e4e4e4", "{assembly}");
}

#[test]
fn a_publish_on_the_base_branch_along_the_stack_records_the_merge() {
    let mut yard = Yard::with_spec();
    // The Yard Log of the branch the Assembly is cut from, opened on `develop`.
    closed(
        &mut yard,
        on_head("feat/parent"),
        "s3",
        &["--base", "develop"],
    );
    yard.git = on_head(BRANCH);
    commit(&mut yard, STARTED, 1_700_000_000, "start", "README.md");
    let (output, started) = start(&yard, &["--base", "feat/parent"]);
    assert!(output.status.success(), "{started}");
    let paths = paths(&yard);
    yard.git = merging(on_head("develop"), &paths, "4e4e4e4", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["published"], true, "{assembly}");
    assert_eq!(assembly["merged"]["commit"], "4e4e4e4", "{assembly}");
}

#[test]
fn a_publish_recorded_from_the_base_branch_records_the_merge_first() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    // The tree on the base branch has the merge checked out.
    on_its_base(&mut yard, &paths, "4e4e4e4", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "4e4e4e4", "{merged}");
    assert_eq!(merged["act"]["by"]["session"], "s2", "{merged}");
    assert_eq!(read["yardLog"]["assembly"]["published"], true);
    let publish = &block(&read, "published")["version"]["act"];
    assert!(
        merged["act"]["revision"].as_u64() < publish["revision"].as_u64(),
        "the publish came first: {merged} {publish}"
    );
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["how"], "merged", "{ship}");
    assert!(ship["end"].get("head").is_none(), "{ship}");
    assert_eq!(ship["end"]["commits"], json!([]));
    assert_eq!(ship["atWork"], 700);
}

#[test]
fn a_refused_publish_records_no_merge_either() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    // A publish recorded before the base branch held Yard Log recorded no merge.
    yard.git = on_head(&paths.base);
    published(&yard, &paths.branch);
    on_its_base(&mut yard, &paths, "4e4e4e4", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = publish(&yard, &paths.branch);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "recorded", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

//! The notice a sub-assembly's merge keeps for its main's last session, in the Yard home: that it
//! merged, with its name and its merge commit, each sub-assembly not yet started that may start
//! now, or that every sub-assembly of the split has merged or been dropped. None where no worktree
//! on the main's branch holds the main's Yard Log, nor where the main's own last session recorded
//! the merge.

use std::fs;

use serde_json::{Value, json};

use super::super::super::parts::{building, main_specifying_with, task};
use super::super::{MAIN, SUB, main_planned, path, planned_main, run};
use super::{AGENT, MERGE, URL, alone, main_git, merged_in, read_in, sub_at_ship};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::SERVED;

/// The notices the Yard home keeps, by session; none where it keeps no file of them.
fn notices(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/notices.json");
    fs::read_to_string(path).map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
}

/// What the shelf's merge says, as its notice opens.
const MERGED: &str = "It merged as 3e3e3e3e3e, and the main's task `shelf` for it is done.";

/// The text of the one notice kept for the main's agent, `s1`, once the sub-assembly Keep a shelf
/// of `yard`'s main, at Ship, records its merge.
fn told_of_merge(yard: &Yard) -> String {
    let (sub, git) = sub_at_ship(yard);
    let (code, shipped) = merged_in(yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    let kept = notices(yard);
    let notices = kept["s1"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{kept}");
    let key = &read_in(yard, &git, (&sub, AGENT))["yardLog"]["key"];
    let named = json!({"name": "Keep a shelf", "key": key, "branch": SUB});
    assert_eq!(notices[0]["assembly"], named);
    assert_eq!(kept.get(AGENT), None, "{kept}");
    notices[0]["text"].as_str().unwrap().to_owned()
}

#[test]
fn a_sub_assembly_s_merge_keeps_a_notice_for_the_main_s_last_session_with_its_name_and_commit() {
    let yard = main_planned();
    assert_eq!(told_of_merge(&yard), MERGED);
}

#[test]
fn the_merge_s_notice_names_each_sub_assembly_that_waited_on_it_and_may_start_now() {
    let yard = planned_main(building(main_specifying_with(&json!([1]))));
    let start = "Start the sub-assembly 2 (\"Share it\") now: each sub-assembly it waits on has \
                 merged.";
    assert_eq!(told_of_merge(&yard), format!("{MERGED} {start}"));
}

#[test]
fn the_merge_s_notice_says_so_where_every_sub_assembly_of_the_split_has_merged_or_been_dropped() {
    let yard = main_planned();
    let mut share = task("share", Some(2), &[SERVED]);
    share["state"] = json!("dropped");
    share["reason"] = json!("Sharing waits.");
    let dropped = yard.write("s1", &json!([share]).to_string(), &[]);
    assert_eq!(dropped["outcome"], "written", "{dropped}");
    let every = "Every sub-assembly of the split has merged or been dropped.";
    assert_eq!(told_of_merge(&yard), format!("{MERGED} {every}"));
}

#[test]
fn where_no_worktree_on_the_main_s_branch_holds_its_yard_log_the_merge_keeps_no_notice() {
    let yard = main_planned();
    let (sub, _) = sub_at_ship(&yard);
    let git = alone(&yard, &sub);
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    assert_eq!(shipped["main"]["told"], false, "{shipped}");
    assert_eq!(notices(&yard), Value::Null);
}

#[test]
fn a_merge_the_main_s_own_last_session_records_keeps_no_notice() {
    let yard = main_planned();
    let (sub, _) = sub_at_ship(&yard);
    let git = main_git(&yard, &[(&sub, SUB)]);
    let tree = path(&yard.scratch);
    let named = ["assembly", "pr", "--session", "s1", "--tree", &tree];
    let pull = [
        "--task", "shelf", "--url", URL, "--number", "8", "--state", "merged",
    ];
    let args = [&named[..], &pull, &["--merge-commit", MERGE]].concat();
    let output = run(&yard, &git, &args);
    let recorded = document("assembly-pr", &output);
    assert_eq!(output.status.code(), Some(0), "{recorded}");
    assert_eq!(recorded["branch"], MAIN);
    assert_eq!(notices(&yard), Value::Null);
}

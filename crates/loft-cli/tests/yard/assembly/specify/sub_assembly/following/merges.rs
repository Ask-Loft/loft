//! That the base moved by the recorded merge of a sub-assembly, as a read gives it: to the main,
//! whether or not git has fetched the merge, until the branch's merge base with its base holds its
//! commit; to a sibling at work, from the main's Yard Log in the worktree on the main's branch, or
//! that no worktree holds it; never to the merged sub-assembly itself. The briefing of a session
//! that starts and the page's read give it too.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::shipping::{AGENT, MERGE, URL, main_git, merged_in, read_in, sub_at_ship};
use super::super::{MAIN, main_planned, path, read, run, seen_from, start, sub_git_on};
use super::{MERGE_BASE, tracking};
use crate::common::Scratch;
use crate::common::served::{Served, log_of};
use crate::common::yard::Yard;

/// The branch of the sub-assembly Share it.
const SHARE_IT: &str = "feat/share-it";

/// A main whose sub-assembly Keep a shelf merged, its agent recording the merge in both Yard Logs,
/// with the merged sub-assembly's key.
fn merged() -> (Yard, Value) {
    let yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    let key = read_in(&yard, &git, (&sub, AGENT))["yardLog"]["key"].clone();
    (yard, key)
}

/// The merge of Keep a shelf, whose key is `key`, as a read gives it.
fn shelf_merge(key: &Value) -> Value {
    json!({"subAssembly": {"number": 1, "name": "Keep a shelf", "key": key}, "commit": MERGE})
}

/// Where the main of `yard`, its git `git`, is told that its base moved.
fn base_moved(yard: &Yard, git: &GitScenario) -> Value {
    read(yard, git, &yard.scratch)["yardLog"]["assembly"]["baseMoved"].clone()
}

#[test]
fn a_read_of_the_main_gives_the_merge_fetched_or_not_until_its_merge_base_holds_its_commit() {
    let (yard, key) = merged();
    let expected = json!({ "merges": [shelf_merge(&key)] });
    // git holds no commit of the merge's name: it has not fetched it.
    let unfetched = tracking(main_git(&yard, &[]));
    assert_eq!(base_moved(&yard, &unfetched), expected);
    let fetched = tracking(main_git(&yard, &[])).ancestry(MERGE, MERGE_BASE, false);
    assert_eq!(base_moved(&yard, &fetched), expected);
    let rebased = tracking(main_git(&yard, &[])).ancestry(MERGE, MERGE_BASE, true);
    assert_eq!(base_moved(&yard, &rebased), Value::Null);
}

/// The sub-assembly Share it of `yard`'s main, started in a worktree of its own: the worktree.
fn share_it_started(yard: &Yard) -> Scratch {
    let (based, tree) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    let git = sub_git_on(yard, (&tree, SHARE_IT), &based);
    let (code, started) = start(yard, &git, (&tree, "share"), &[]);
    assert_eq!(code, Some(0), "{started}");
    tree
}

#[test]
fn a_sibling_at_work_reads_the_merge_from_its_main_s_yard_log_in_the_worktree_on_its_branch() {
    let (yard, key) = merged();
    let tree = share_it_started(&yard);
    let git = seen_from(&yard, (&tree, SHARE_IT), true, &[]);
    let main_key = yard.read("s1", &[])["yardLog"]["key"].clone();
    let given = &read(&yard, &git, &tree)["yardLog"]["assembly"]["baseMoved"];
    assert_eq!(
        given,
        &json!({"main": {"key": main_key, "found": true, "branch": MAIN},
                "merges": [shelf_merge(&key)]})
    );
}

#[test]
fn where_no_worktree_on_the_main_s_branch_holds_its_yard_log_a_sibling_reads_so_and_no_merge() {
    let (yard, _) = merged();
    let tree = share_it_started(&yard);
    let alone = seen_from(&yard, (&tree, SHARE_IT), false, &[]);
    let given = &read(&yard, &alone, &tree)["yardLog"]["assembly"]["baseMoved"];
    assert_eq!(given["main"]["found"], false, "{given}");
    let why = given["main"]["why"].as_str().unwrap();
    assert!(
        why.contains("no worktree holds the main Assembly's Yard Log"),
        "{why}"
    );
    assert_eq!(given["merges"], json!([]));
}

#[test]
fn a_read_of_the_merged_sub_assembly_itself_gives_no_notice_of_its_own_merge() {
    let yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    // The main's agent records the merge where no worktree holds the sub-assembly's Yard Log, so
    // the sub-assembly stays at work.
    let tree = path(&yard.scratch);
    let args = [
        "assembly",
        "pr",
        "--session",
        "s1",
        "--tree",
        &tree,
        "--task",
        "shelf",
        "--url",
        URL,
        "--number",
        "8",
        "--state",
        "merged",
        "--merge-commit",
        MERGE,
    ];
    let recorded = run(&yard, &main_git(&yard, &[]), &args);
    assert_eq!(recorded.status.code(), Some(0), "{recorded:?}");
    let moves = &yard.read("s1", &[])["yardLog"]["assembly"]["moves"];
    assert_eq!(moves[0]["commit"], MERGE, "{moves}");
    let read = read_in(&yard, &git, (&sub, AGENT));
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "ship", "{assembly}");
    assert_eq!(assembly["baseMoved"]["main"]["found"], true, "{assembly}");
    assert_eq!(assembly["baseMoved"]["merges"], json!([]));
}

#[test]
fn the_briefing_of_a_session_that_starts_names_the_merge_that_moved_the_base() {
    let (yard, key) = merged();
    let git = tracking(main_git(&yard, &[]));
    let tree = path(&yard.scratch);
    let args = ["read", "--session", "s1", "--context", "--tree", &tree];
    let briefed = crate::common::yard::document("read", &run(&yard, &git, &args));
    let context = &briefed["context"];
    assert_eq!(
        context["baseMoved"],
        json!([shelf_merge(&key)]),
        "{context}"
    );
    let text = context["text"].as_str().unwrap();
    assert!(
        text.contains("The base moved by the merge of a sub-assembly"),
        "{text}"
    );
    assert!(
        text.contains(&format!("- Keep a shelf merged as `{MERGE}`")),
        "{text}"
    );
}

#[test]
fn the_page_reads_the_merge_that_moved_the_main_s_base() {
    let (yard, key) = merged();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let page = log_of(&yard, &served, MAIN);
    let given = &page["yardLog"]["assembly"]["baseMoved"];
    assert_eq!(given, &json!({ "merges": [shelf_merge(&key)] }));
}

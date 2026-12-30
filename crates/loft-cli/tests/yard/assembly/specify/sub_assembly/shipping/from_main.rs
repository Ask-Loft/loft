//! A sub-assembly's merge recorded by its main's agent with `loft yard assembly pr --task`, where
//! the sub-assembly's session has ended: the main's task done and the move of its base recorded
//! in one Act of the main's Yard Log, and the merge recorded in the sub-assembly's Yard Log too
//! where a worktree on its branch holds it; a merge recorded already left as it is; and a task
//! that names no sub-assembly, or one that has not started, refused by name.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::super::{MAIN, SUB, main_planned, path, run};
use super::{AGENT, MERGE, URL, main_git, merged_in, read_in, sub_at_ship};
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{Yard, block, document};

/// `loft yard assembly pr --task <task>` with `state` and `extra` arguments, as the main's agent,
/// `s1`, in the main's worktree, with git answering from `git`.
fn by_main(
    yard: &Yard,
    git: &GitScenario,
    (task, state): (&str, &str),
    extra: &[&str],
) -> std::process::Output {
    let tree = path(&yard.scratch);
    let named = [
        "assembly",
        "pr",
        "--session",
        "s1",
        "--tree",
        &tree,
        "--task",
        task,
    ];
    let pull = ["--url", URL, "--number", "8", "--state", state];
    run(yard, git, &[&named[..], &pull, extra].concat())
}

/// [`by_main`] recording the sub-assembly's pull request merged by [`MERGE`] for `task`: its exit
/// status and document.
fn merged_by_main(yard: &Yard, git: &GitScenario, task: &str) -> (Option<i32>, Value) {
    let output = by_main(yard, git, (task, "merged"), &["--merge-commit", MERGE]);
    (output.status.code(), document("assembly-pr", &output))
}

#[test]
fn the_main_s_agent_records_the_merge_of_the_sub_assembly_its_task_names_in_both_yard_logs() {
    let yard = main_planned();
    let (sub, sub_git) = sub_at_ship(&yard);
    let revision = yard.read("s1", &[])["revision"].as_u64().unwrap();
    let git = main_git(&yard, &[(&sub, SUB)]);
    let (code, recorded) = merged_by_main(&yard, &git, "shelf");
    assert_eq!(code, Some(0), "{recorded}");
    assert_eq!(recorded["outcome"], "recorded");
    assert_eq!(recorded["branch"], MAIN);
    assert_eq!(recorded["task"], json!({"id": "shelf", "commit": MERGE}));
    let main = yard.read("s1", &[]);
    assert_eq!(main["revision"], revision + 1, "one Act of the main's own");
    let task = &block(&main, "shelf")["version"];
    assert_eq!(task["body"]["state"], "done", "{task}");
    assert_eq!(task["body"]["commit"], MERGE);
    let moved = &main["yardLog"]["assembly"]["moves"][0];
    assert_eq!(moved["commit"], MERGE, "{main}");
    assert_eq!(moved["act"], task["act"]);
    let read = read_in(&yard, &sub_git, (&sub, AGENT));
    let given = &recorded["subAssembly"];
    assert_eq!(given["key"], read["yardLog"]["key"]);
    assert_eq!(given["branch"], SUB);
    assert_eq!(given["recorded"], true, "{given}");
    assert_eq!(given["revision"], read["revision"]);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "shipped", "{assembly}");
    assert_eq!(assembly["merged"]["commit"], MERGE);
    let pull = assembly["pulls"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(pull["state"], "merged", "{pull}");
    assert_eq!(pull["act"]["by"]["session"], "s1");
}

#[test]
fn where_no_worktree_holds_the_sub_assembly_s_yard_log_the_main_records_the_merge_alone() {
    let yard = main_planned();
    let (sub, _) = sub_at_ship(&yard);
    let before = snapshot(&sub.0);
    let git = main_git(&yard, &[]);
    let (code, recorded) = merged_by_main(&yard, &git, "shelf");
    assert_eq!(code, Some(0), "{recorded}");
    assert_eq!(recorded["outcome"], "recorded");
    let given = &recorded["subAssembly"];
    assert_eq!(given["recorded"], false, "{given}");
    let why = given["why"].as_str().unwrap();
    assert!(why.contains(&format!("no worktree on `{SUB}`")), "{why}");
    let main = yard.read("s1", &[]);
    assert_eq!(block(&main, "shelf")["version"]["body"]["state"], "done");
    assert!(
        snapshot(&sub.0) == before,
        "the sub-assembly's tree changed"
    );
}

#[test]
fn a_merge_recorded_already_for_the_task_is_left_as_it_is_in_both_yard_logs() {
    let yard = main_planned();
    let (sub, sub_git) = sub_at_ship(&yard);
    let (code, shipped) = merged_in(&yard, &sub_git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    assert_eq!(shipped["main"]["told"], true, "{shipped}");
    let git = main_git(&yard, &[(&sub, SUB)]);
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let revision = yard.read("s1", &[])["revision"].clone();
    for _ in 0..2 {
        let (code, again) = merged_by_main(&yard, &git, "shelf");
        assert_eq!(code, Some(0), "{again}");
        assert_eq!(again["outcome"], "unchanged", "{again}");
        assert_eq!(again["revision"], revision);
        assert_eq!(again["subAssembly"]["recorded"], true, "{again}");
        let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
        assert!(after == before, "a file changed");
    }
    let main = yard.read("s1", &[]);
    let moves = main["yardLog"]["assembly"]["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 1, "{moves:?}");
}

#[test]
fn a_task_naming_no_sub_assembly_or_one_not_started_is_refused_naming_it_and_changes_nothing() {
    let yard = main_planned();
    let git = main_git(&yard, &[]);
    let before = snapshot(&yard.scratch.0);
    for (task, says) in [
        ("launch", "names no sub-assembly"),
        ("share", "which has not started"),
    ] {
        let (code, refused) = merged_by_main(&yard, &git, task);
        assert_eq!(code, Some(1), "{refused}");
        assert_eq!(refused["outcome"], "refused");
        let error = &refused["errors"][0];
        assert_eq!(error["kind"], "task", "{refused}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(&format!("`{task}`")), "{message}");
        assert!(message.contains(says), "{message}");
        assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    }
}

#[test]
fn a_merge_recorded_for_a_task_with_an_address_that_is_no_web_address_is_refused_in_both_yard_logs()
{
    let yard = main_planned();
    let (sub, _) = sub_at_ship(&yard);
    let git = main_git(&yard, &[(&sub, SUB)]);
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let tree = path(&yard.scratch);
    let named = ["assembly", "pr", "--session", "s1", "--tree", &tree];
    let pull = [
        "--task",
        "shelf",
        "--url",
        "javascript:alert(document.domain)",
        "--number",
        "8",
        "--state",
        "merged",
        "--merge-commit",
        MERGE,
    ];
    let output = run(&yard, &git, &[&named[..], &pull].concat());
    let refused = document("assembly-pr", &output);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "url", "{refused}");
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed");
}

#[test]
fn a_task_named_for_a_pull_request_not_merged_is_a_usage_error_and_changes_nothing() {
    let yard = main_planned();
    let git = main_git(&yard, &[]);
    let before = snapshot(&yard.scratch.0);
    let output = by_main(&yard, &git, ("shelf", "open"), &["--commit", "c8c8c8c"]);
    assert_eq!(output.status.code(), Some(2));
    let said = stderr(&output);
    assert!(said.contains("--state merged"), "{said}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

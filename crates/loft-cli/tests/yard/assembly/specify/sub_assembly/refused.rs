//! The starts of a sub-assembly that are refused, naming why, and write no file in either
//! worktree: a main whose Yard Log no worktree on its branch holds, or holds unreadable; a main
//! that is not at Build with its plan approved, or is itself a sub-assembly; and a task that is not
//! open, names no sub-assembly, or names one that has started. `--parent` given with `--base` or
//! `--name` is a usage error.

use std::fs;
use std::process::{Child, Output, Stdio};

use serde_json::json;
use software_plant::GitScenario;

use super::super::parts::{ADDED, main_building, main_specifying, task};
use super::{MAIN, SUB, main_planned, path, run, seen_from, start};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// The message that refuses the start of the sub-assembly for `task` in the worktree `sub`, with
/// git answering from `git`; neither `yard`'s worktree nor `sub`'s changes.
fn refused(yard: &Yard, git: &GitScenario, sub: &Scratch, task: &str) -> String {
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let (code, refused) = start(yard, git, (sub, task), &[]);
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed in a worktree");
    assert!(!sub.0.join(".yard").join(SUB).exists(), "{refused}");
    let error = &refused["errors"][0];
    assert_eq!(error["kind"], "parent", "{refused}");
    error["message"].as_str().unwrap().to_owned()
}

/// The sub-assembly's worktree, and git as it sees it, with the main's worktree listed.
fn beside(yard: &Yard) -> (Scratch, GitScenario) {
    let sub = Scratch::empty();
    let git = seen_from(yard, (&sub, SUB), true, &[]);
    (sub, git)
}

#[test]
fn a_main_whose_yard_log_no_worktree_on_its_branch_holds_readably_is_refused_naming_its_branch() {
    let yard = main_planned();
    let sub = Scratch::empty();
    let unlisted = seen_from(&yard, (&sub, SUB), false, &[]);
    let message = refused(&yard, &unlisted, &sub, "shelf");
    assert!(
        message.contains(&format!("no worktree on `{MAIN}`")),
        "{message}"
    );
    // A copy of the main's Yard Log under the sub-assembly's own tree is not looked for.
    let copied = sub.0.join(".yard").join(MAIN);
    fs::create_dir_all(&copied).unwrap();
    let root = fs::read(yard.folder(MAIN).join("yardlog.yaml")).unwrap();
    fs::write(copied.join("yardlog.yaml"), root).unwrap();
    let message = refused(&yard, &unlisted, &sub, "shelf");
    assert!(
        message.contains(&format!("no worktree on `{MAIN}`")),
        "{message}"
    );
    let listed = seen_from(&yard, (&sub, SUB), true, &[]);
    let file = yard.folder(MAIN).join("yardlog.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen("revision:", "revision: [", 1)).unwrap();
    let message = refused(&yard, &listed, &sub, "shelf");
    assert!(
        message.contains(&format!("Yard Log of `{MAIN}` cannot be read")),
        "{message}"
    );
}

#[test]
fn a_main_not_at_build_or_whose_plan_is_not_approved_is_refused_naming_its_station() {
    let specifying = main_specifying();
    let (sub, git) = beside(&specifying);
    let message = refused(&specifying, &git, &sub, "shelf");
    assert!(message.contains("is at `specify`"), "{message}");
    let building = main_building();
    let tasks = [task("shelf", Some(1), &[ADDED])];
    let written = building.write("s1", &json!(tasks).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let (sub, git) = beside(&building);
    let message = refused(&building, &git, &sub, "shelf");
    assert!(message.contains("is at `build`"), "{message}");
    assert!(message.contains("has not approved its plan"), "{message}");
}

#[test]
fn a_main_that_is_itself_a_sub_assembly_is_refused_saying_it_is_not_split_again() {
    let yard = main_planned();
    let (sub, git) = beside(&yard);
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    let deeper = Scratch::empty();
    let git = seen_from(&yard, (&deeper, "feat/deeper"), true, &[(&sub, SUB)]);
    let before = (
        snapshot(&yard.scratch.0),
        snapshot(&sub.0),
        snapshot(&deeper.0),
    );
    let parent = format!("{SUB}:specify");
    let tree = path(&deeper);
    let args = [
        "assembly",
        "start",
        "--session",
        "s1",
        "--parent",
        &parent,
        "--tree",
        &tree,
    ];
    let output = run(&yard, &git, &args);
    let refused = document("assembly-start", &output);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("a sub-assembly is not split again"),
        "{message}"
    );
    let after = (
        snapshot(&yard.scratch.0),
        snapshot(&sub.0),
        snapshot(&deeper.0),
    );
    assert!(after == before, "a file changed in a worktree");
}

#[test]
fn a_task_not_open_naming_no_sub_assembly_or_one_started_is_refused_naming_the_task() {
    let yard = main_planned();
    let (sub, git) = beside(&yard);
    let message = refused(&yard, &git, &sub, "launch");
    assert!(
        message.contains("the task `launch` names no sub-assembly"),
        "{message}"
    );
    let message = refused(&yard, &git, &sub, "lamp");
    assert!(message.contains("no task `lamp`"), "{message}");
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    let again = Scratch::empty();
    let git = seen_from(&yard, (&again, "feat/again"), true, &[(&sub, SUB)]);
    let before = snapshot(&again.0);
    let (code, refused_again) = start(&yard, &git, (&again, "shelf"), &[]);
    assert_eq!(code, Some(1), "{refused_again}");
    let message = refused_again["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("the task `shelf` names a sub-assembly that started"),
        "{message}"
    );
    assert!(snapshot(&again.0) == before, "a file changed");
    let active = json!([{"id": "share", "kind": "task", "stage": "build", "title": "share",
                         "state": "active"}]);
    let written = yard.write("s1", &active.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let message = refused(&yard, &git, &again, "share");
    assert!(
        message.contains("the task `share` is `active`"),
        "{message}"
    );
}

#[test]
fn starts_from_one_task_at_once_leave_no_yard_log_in_the_worktree_of_each_start_refused() {
    let yard = main_planned();
    let parent = format!("{MAIN}:shelf");
    let subs: Vec<(Scratch, String)> = (0..4)
        .map(|at| (Scratch::empty(), format!("feat/shelf-{at}")))
        .collect();
    // Each start runs in a worktree of its own, with git as that worktree sees it, all at once:
    // git lists every worktree of the repository from each.
    let running: Vec<Child> = (subs.iter())
        .map(|(sub, branch)| {
            let others: Vec<(&Scratch, &str)> = (subs.iter())
                .filter(|(_, other)| other != branch)
                .map(|(other, on)| (other, on.as_str()))
                .collect();
            let git = seen_from(&yard, (sub, branch), true, &others);
            let mut command = yard.scratch.command(None, &yard.clock);
            let plant = sub.plant();
            fs::create_dir_all(&plant).unwrap();
            git.install(&plant).apply(&mut command);
            let tree = path(sub);
            let args = [
                "yard",
                "assembly",
                "start",
                "--session",
                "s1",
                "--parent",
                &parent,
                "--tree",
                &tree,
                "--format",
                "json",
            ];
            (command
                .args(args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()))
            .spawn()
            .unwrap()
        })
        .collect();
    let ended: Vec<Output> = (running.into_iter())
        .map(|child| child.wait_with_output().unwrap())
        .collect();
    let started = ended
        .iter()
        .filter(|output| output.status.success())
        .count();
    let orphaned: Vec<(&str, String)> = (subs.iter().zip(&ended))
        .filter(|((sub, branch), output)| {
            !output.status.success() && sub.0.join(".yard").join(branch).exists()
        })
        .map(|((_, branch), output)| {
            let said = document("assembly-start", output);
            (branch.as_str(), said["errors"][0]["message"].to_string())
        })
        .collect();
    assert!(
        orphaned.is_empty(),
        "{started} started; a refused start left its Yard Log: {orphaned:#?}"
    );
    assert_eq!(started, 1, "one start of the task goes through");
}

#[test]
fn a_start_with_parent_given_base_or_name_as_well_is_a_usage_error() {
    let yard = main_planned();
    let (sub, git) = beside(&yard);
    let parent = format!("{MAIN}:shelf");
    let tree = path(&sub);
    for extra in [["--base", "develop"], ["--name", "Mine"]] {
        let mut args = vec!["assembly", "start", "--session", "s1", "--parent", &parent];
        args.extend_from_slice(&["--tree", &tree]);
        args.extend_from_slice(&extra);
        let output = run(&yard, &git, &args);
        assert_eq!(output.status.code(), Some(2), "{extra:?}");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("--parent"), "{said}");
    }
    assert!(!sub.0.join(".yard").exists());
}

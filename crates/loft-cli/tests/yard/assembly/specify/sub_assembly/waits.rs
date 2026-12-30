//! A main Assembly's sub-assemblies by what they wait on: once the person approves the main's
//! plan, a read and the page give each sub-assembly not yet started as ready to start, as waiting
//! on one neither shipped nor dropped, or as blocked by one dropped; the start of one that waits is
//! refused and writes nothing, and one that is blocked starts where the person has it started.

use serde_json::{Value, json};

use super::super::parts::{ADDED, building, main_building, main_specifying_with, task};
use super::shipping::{MERGE, URL, main_git};
use super::{SUB, main_planned, path, planned_main, run, seen_from, start};
use crate::common::Scratch;
use crate::common::served::{Served, log_of};
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};
use crate::yard::assembly::assembly;

/// The branch of the sub-assembly Share it.
const SHARING: &str = "feat/share-it";

/// A main whose split's second sub-assembly, Share it, waits on the first, Keep a shelf: its agent
/// at Build with its plan approved.
fn main_waiting() -> Yard {
    planned_main(building(main_specifying_with(&json!([1]))))
}

/// The sub-assemblies not yet started that a read of `yard`'s main gives, as they stand to start.
fn starts(yard: &Yard) -> Value {
    assembly(yard)["starts"].clone()
}

/// The start of the sub-assembly for `task`, by session `s1`, in a worktree of its own on
/// `branch`: its exit status and document.
fn started(yard: &Yard, (task, branch): (&str, &str)) -> (Option<i32>, Value) {
    let sub = Scratch::empty();
    let git = seen_from(yard, (&sub, branch), true, &[]);
    start(yard, &git, (&sub, task), &[])
}

#[test]
fn once_the_plan_is_approved_every_sub_assembly_that_waits_on_none_reads_as_ready_in_one_read() {
    let unplanned = main_building();
    let given = assembly(&unplanned);
    assert_eq!(given.get("starts"), None, "{given}");
    let yard = main_planned();
    assert_eq!(
        starts(&yard),
        json!([{"subAssembly": 1, "name": "Keep a shelf", "state": "ready"},
               {"subAssembly": 2, "name": "Share it", "state": "ready"}])
    );
}

#[test]
fn a_sub_assembly_that_waits_on_one_at_work_reads_as_waiting_and_its_start_writes_nothing() {
    let yard = main_waiting();
    let waiting = json!({"subAssembly": 2, "name": "Share it", "state": "waiting", "on": [1],
                         "says": "It starts once the sub-assembly 1 (\"Keep a shelf\") merges."});
    let ready = json!({"subAssembly": 1, "name": "Keep a shelf", "state": "ready"});
    assert_eq!(starts(&yard), json!([ready, waiting]));
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let read = yard.read("s1", &[]);
    let page = log_of(&yard, &served, read["branch"].as_str().unwrap());
    let subs = &page["yardLog"]["assembly"]["subAssemblies"];
    assert_eq!(subs[0]["start"], json!({"state": "ready"}), "{subs}");
    assert_eq!(subs[1]["start"]["state"], "waiting", "{subs}");
    assert_eq!(subs[1]["start"]["says"], waiting["says"], "{subs}");

    let sub = Scratch::empty();
    let git = seen_from(&yard, (&sub, SHARING), true, &[]);
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let (code, refused) = start(&yard, &git, (&sub, "share"), &[]);
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "parent", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    for words in [
        "the sub-assembly 2 (\"Share it\") waits on the sub-assembly 1 (\"Keep a shelf\")",
        "neither shipped nor dropped",
        "the main's last session is told once the last of them merges",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed in a worktree");
}

#[test]
fn a_sub_assembly_reads_as_ready_and_starts_once_the_one_it_waits_on_has_merged() {
    let yard = main_waiting();
    let (code, first) = started(&yard, ("shelf", SUB));
    assert_eq!(code, Some(0), "{first}");
    assert_eq!(starts(&yard)[0]["state"], "waiting", "{}", starts(&yard));
    let tree = path(&yard.scratch);
    let merged = [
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
    let output = run(&yard, &main_git(&yard, &[]), &merged);
    let recorded = document("assembly-pr", &output);
    assert_eq!(output.status.code(), Some(0), "{recorded}");
    assert_eq!(
        starts(&yard),
        json!([{"subAssembly": 2, "name": "Share it", "state": "ready"}])
    );
    let (code, second) = started(&yard, ("share", SHARING));
    assert_eq!(code, Some(0), "{second}");
}

#[test]
fn a_sub_assembly_that_waits_on_a_dropped_one_reads_as_blocked_and_starts_if_the_person_has_it() {
    let yard = main_waiting();
    let mut dropped = task("shelf", Some(1), &[ADDED]);
    dropped["state"] = json!("dropped");
    dropped["reason"] = json!("The shelf comes later.");
    let written = yard.write("s1", &json!([dropped]).to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let says = "It waits on the sub-assembly 1 (\"Keep a shelf\"), which was dropped: the person \
                drops it or has it started.";
    assert_eq!(
        starts(&yard),
        json!([{"subAssembly": 2, "name": "Share it", "state": "blocked", "on": [1],
                "says": says}])
    );
    let (code, started) = started(&yard, ("share", SHARING));
    assert_eq!(code, Some(0), "{started}");
}

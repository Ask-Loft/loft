//! The start of a sub-assembly: its root names the main's Yard Log, the main's stage that holds
//! the task and the task as its parent; it takes the main's base branch, whatever git's reflog and
//! `--default-base` say, and the name and size the split gives it; its gate intent agreed reads as
//! passed by the person's approval of the main's intent, its cycle at Intent ended as accepted in
//! the main and the next started at Specify; and the main's task, which the worktree on the main's
//! branch holds, stays open naming the sub-assembly by its key and its branch.

use std::fs;

use serde_json::json;

use super::{MAIN, SUB, main_planned, path, read, seen_from, start};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::block;

#[test]
fn a_start_with_parent_opens_a_sub_assembly_naming_the_main_its_stage_and_its_task() {
    let yard = main_planned();
    let sub = Scratch::empty();
    let git = seen_from(&yard, (&sub, SUB), true, &[]);
    let (code, started) = start(
        &yard,
        &git,
        (&sub, "shelf"),
        &["--default-base", "feat/fallback"],
    );
    assert_eq!(code, Some(0), "{started}");
    let main = yard.read("s1", &[]);
    let key = main["yardLog"]["key"].as_str().unwrap();
    let task = block(&main, "shelf")["key"].as_str().unwrap();
    let build = block(&main, "build")["key"].as_str().unwrap();
    let root = fs::read_to_string(sub.0.join(".yard").join(SUB).join("yardlog.yaml")).unwrap();
    let link = format!("parent:\n  key: {key}\n  openedBy: {build}\n  task: {task}\n");
    assert!(root.contains(&link), "{root}");
    assert!(root.contains("\nbase: \"develop\"\n"), "{root}");
    assert_eq!(main["yardLog"]["base"], "develop");
    assert_eq!(started["base"], "develop");
    assert_eq!(
        started["parent"],
        json!({"key": key, "branch": MAIN, "task": task})
    );
    let given = read(&yard, &git, &sub);
    assert_eq!(
        given["yardLog"]["parent"],
        json!({"key": key, "openedBy": build, "task": task})
    );
    assert_eq!(given["yardLog"]["assembly"]["name"], "Keep a shelf");
    assert_eq!(started["assembly"]["name"], "Keep a shelf");
    let intent = &block(&given, "intent")["version"]["body"];
    assert_eq!(intent["size"], json!({"size": "M", "source": "split"}));
}

#[test]
fn a_sub_assembly_s_gate_intent_agreed_reads_as_passed_by_the_main_s_approval_at_specify() {
    let yard = main_planned();
    let sub = Scratch::empty();
    let git = seen_from(&yard, (&sub, SUB), true, &[]);
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    assert_eq!(started["assembly"]["station"], "specify");
    let main = yard.read("s1", &[]);
    let given = read(&yard, &git, &sub);
    let assembly = &given["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify");
    let gate = &assembly["gates"][0];
    assert_eq!(
        (&gate["id"], &gate["state"]),
        (&json!("intent-agreed"), &json!("passed"))
    );
    let passed = &gate["passed"];
    assert_eq!(passed["block"], block(&main, "intent")["key"]);
    assert_eq!(passed["main"], main["yardLog"]["key"]);
    assert_eq!(
        passed["act"]["by"],
        json!({"name": "Ada Reader", "email": "ada@example.com"})
    );
    let order = &assembly["cycles"][0];
    assert_eq!(order["station"], "order");
    assert_eq!(order["end"]["how"], "accepted");
    assert_eq!(order["end"]["main"], main["yardLog"]["key"]);
    assert_eq!(assembly["cycles"][1]["station"], "specify");
    assert_eq!(
        given["submissions"],
        json!([]),
        "nothing is put to the person"
    );
    let intent = &block(&given, "intent")["version"]["body"];
    let aims = &block(&main, "intent")["version"]["body"]["aims"];
    assert_eq!(intent["aims"], json!([aims[0]]));
    assert_eq!(intent.get("split"), None, "{intent}");
    assert_eq!(intent["markdown"], "Books lie on the floor.");
}

#[test]
fn the_main_s_task_in_the_worktree_on_its_branch_stays_open_naming_the_sub_assembly() {
    let yard = main_planned();
    let sub = Scratch::empty();
    // A copy of the main's Yard Log under the sub-assembly's own tree is never the main's.
    let copied = sub.0.join(".yard").join(MAIN);
    fs::create_dir_all(&copied).unwrap();
    for entry in fs::read_dir(yard.folder(MAIN)).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            fs::copy(entry.path(), copied.join(entry.file_name())).unwrap();
        }
    }
    let copy = snapshot(&copied);
    let git = seen_from(&yard, (&sub, SUB), true, &[]);
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    assert!(snapshot(&copied) == copy, "the copy changed");
    let main = yard.read("s1", &[]);
    let shelf = &block(&main, "shelf")["version"]["body"];
    assert_eq!(shelf["state"], "open");
    assert_eq!(shelf["subAssembly"], 1);
    assert_eq!(shelf["subAssemblyKey"], started["assembly"]["key"]);
    assert_eq!(shelf["subAssemblyBranch"], SUB);
    let tree = path(&sub);
    assert_eq!(started["tree"], tree);
}

#[test]
fn a_start_cut_short_before_the_sub_assembly_s_yard_log_was_saved_can_be_made_again() {
    let yard = main_planned();
    let sub = Scratch::empty();
    let git = seen_from(&yard, (&sub, SUB), true, &[]);
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    // The process ended after the main's task recorded the start and before the sub-assembly's
    // Yard Log was saved: the main names a Yard Log that no worktree holds.
    fs::remove_dir_all(sub.0.join(".yard").join(SUB)).unwrap();
    let (code, again) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(
        code,
        Some(0),
        "the task holds its claim on a Yard Log never saved: {again}"
    );
}

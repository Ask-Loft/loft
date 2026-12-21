//! A sub-assembly's merge, recorded by its own agent, reaching its main: the main's task for it
//! done with the merge commit and the move of the main's base, in an Act of the main's Yard Log
//! as the worktree on the main's branch holds it; and, where no worktree on the main's branch
//! holds it, the merge recorded in the sub-assembly alone.

use std::fs;
use std::path::Path;

use serde_json::json;

use super::super::{MAIN, SUB, main_planned};
use super::{AGENT, MERGE, alone, merged_in, read_in, sub_at_ship};
use crate::common::snapshot::snapshot;
use crate::common::yard::block;

/// Copies every file under `from` to the same place under `to`.
fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copied(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

#[test]
fn a_sub_assembly_s_merge_makes_its_main_s_task_done_with_the_merge_commit_in_the_main_s_own_act() {
    let yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    let before = yard.read("s1", &[]);
    let revision = before["revision"].as_u64().unwrap();
    // A copy of the main's Yard Log under the sub-assembly's `.yard/`, as a merge that brings
    // `.yard/` in leaves one, is not the main's: the worktree on the main's branch holds that.
    let copy = sub.0.join(".yard").join(MAIN);
    copied(&yard.folder(MAIN), &copy);
    let kept = snapshot(&copy);
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    let main = yard.read("s1", &[]);
    assert_eq!(main["revision"], revision + 1, "one Act of the main's own");
    let told = json!({"told": true, "key": main["yardLog"]["key"], "branch": MAIN,
                      "task": "shelf", "revision": revision + 1});
    assert_eq!(shipped["main"], told);
    let task = &block(&main, "shelf")["version"];
    assert_eq!(task["body"]["state"], "done", "{task}");
    assert_eq!(task["body"]["commit"], MERGE);
    assert_eq!(task["act"]["revision"], revision + 1);
    assert_eq!(task["act"]["by"]["session"], AGENT, "{task}");
    let read = read_in(&yard, &git, (&sub, AGENT));
    let merge = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merge["commit"], MERGE);
    assert_eq!(read["branch"], SUB);
    assert_ne!(read["yardLog"]["key"], main["yardLog"]["key"]);
    assert!(
        snapshot(&copy) == kept,
        "the copy under the sub-assembly's tree changed"
    );
}

#[test]
fn a_read_of_the_main_gives_the_sub_assembly_s_merge_among_its_base_s_moves() {
    let yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    let before = yard.read("s1", &[])["yardLog"]["assembly"].clone();
    assert!(before.get("moves").is_none(), "{before}");
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    let main = yard.read("s1", &[]);
    let all = &main["yardLog"]["assembly"]["moves"];
    let key = read_in(&yard, &git, (&sub, AGENT))["yardLog"]["key"].clone();
    let merge = &all[0];
    assert_eq!(merge["kind"], "merged", "{all}");
    assert_eq!(
        merge["subAssembly"],
        json!({"number": 1, "name": "Keep a shelf", "key": key})
    );
    assert_eq!(merge["commit"], MERGE);
    assert_eq!(merge["act"], block(&main, "shelf")["version"]["act"]);
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
}

#[test]
fn where_no_worktree_holds_the_main_s_yard_log_the_merge_is_recorded_in_the_sub_assembly_alone() {
    let yard = main_planned();
    let (sub, _) = sub_at_ship(&yard);
    let before = snapshot(&yard.scratch.0);
    let git = alone(&yard, &sub);
    let (code, shipped) = merged_in(&yard, &git, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{shipped}");
    assert_eq!(shipped["outcome"], "shipped");
    assert_eq!(shipped["main"]["told"], false, "{shipped}");
    let why = shipped["main"]["why"].as_str().unwrap();
    assert!(
        why.contains("no worktree on the main Assembly's branch"),
        "{why}"
    );
    assert!(
        snapshot(&yard.scratch.0) == before,
        "the main's tree changed"
    );
    let read = read_in(&yard, &git, (&sub, AGENT));
    assert_eq!(read["yardLog"]["assembly"]["state"], "shipped");
    let main = yard.read("s1", &[]);
    assert_eq!(block(&main, "shelf")["version"]["body"]["state"], "open");
}

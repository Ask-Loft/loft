//! A `--parent` given to a write of a Yard Log already open: the write records the parent where the
//! base is the parent's branch already, and is refused where it cannot.

use std::fs;
use std::process::Stdio;

use serde_json::json;

use super::{
    BUILD, PARENT, PLAN, PRODUCT, REVIEW, W4, WAVE, nested, parent_keys, refusal, root, wave_git,
    write,
};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block, document, on_head as on};
use crate::yard::connected::mode::{connected, entries, pairs};

/// The root's lines that record the parent of `parent_keys`.
fn link((key, opened_by): &(String, String)) -> String {
    format!("parent:\n  key: {key}\n  openedBy: {opened_by}\n")
}

/// As [`nested`], the wave cut from its parent's branch, its Yard Log opened by a write that named
/// no parent.
fn opened_first() -> (Yard, Scratch) {
    let (mut yard, parent) = nested();
    yard.git = wave_git(&yard, &parent, PRODUCT);
    let (code, written) = write(&yard, BUILD, &[]);
    assert_eq!(code, Some(0), "{written}");
    let root = root(&yard, WAVE);
    assert!(!root.contains("parent"), "{root}");
    (yard, parent)
}

/// Holds a write of `batch` that names `named` as the parent to a refusal that writes no file: its
/// message.
fn refused(yard: &Yard, batch: &str, named: &str) -> String {
    let before = snapshot(&yard.scratch.0);
    let (code, written) = write(yard, batch, &["--parent", named]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    message.to_owned()
}

#[test]
fn a_later_write_records_the_parent_found_in_the_worktree_on_its_branch() {
    let (mut yard, parent) = opened_first();
    let (code, written) = write(&yard, REVIEW, &["--parent", PARENT]);
    assert_eq!(code, Some(0), "{written}");
    let keys = parent_keys(&mut yard, &parent);
    let root = root(&yard, WAVE);
    assert!(root.contains(&link(&keys)), "{root}");
    block(&yard.read("s1", &[]), "review");
}

#[test]
fn a_later_write_records_the_parent_found_under_the_wave_s_own_yard_folder() {
    let mut yard = Yard::on(WAVE);
    yard.git = on(PRODUCT);
    yard.write("s1", PLAN, &[]);
    yard.git = on(WAVE).cut_from(PRODUCT);
    write(&yard, BUILD, &[]);
    let (code, written) = write(&yard, REVIEW, &["--parent", PARENT]);
    assert_eq!(code, Some(0), "{written}");
    assert!(root(&yard, WAVE).contains("\nparent:\n"));
}

#[test]
fn a_later_write_that_names_the_parent_leaves_the_base_branch_as_it_was() {
    let (yard, _parent) = opened_first();
    let base = format!("base: \"{PRODUCT}\"\n");
    assert!(root(&yard, WAVE).contains(&base));
    write(&yard, REVIEW, &["--parent", PARENT]);
    let root = root(&yard, WAVE);
    assert!(root.contains(&format!("{base}parent:\n")), "{root}");
}

#[test]
fn a_later_write_of_no_block_records_the_parent() {
    let (mut yard, parent) = opened_first();
    let before = yard.read("s1", &[]);
    let (code, written) = write(&yard, "[]", &["--parent", PARENT]);
    assert_eq!((code, &written["blocks"]), (Some(0), &json!([])));
    let revision = before["revision"].as_u64().unwrap();
    assert_eq!(written["revision"], revision + 1);
    let keys = parent_keys(&mut yard, &parent);
    let root = root(&yard, WAVE);
    assert!(root.contains(&link(&keys)), "{root}");
}

#[test]
fn a_later_write_that_names_the_parent_leaves_the_parent_s_files_as_they_are() {
    let (yard, parent) = opened_first();
    let before = snapshot(&parent.0);
    let (code, _) = write(&yard, REVIEW, &["--parent", PARENT]);
    assert_eq!(code, Some(0));
    assert!(
        snapshot(&parent.0) == before,
        "the parent's Yard Log changed"
    );
}

#[test]
fn a_parent_given_to_a_yard_log_that_names_one_already_is_refused_the_same_or_another() {
    let (yard, _parent) = nested();
    write(&yard, BUILD, &["--parent", PARENT]);
    for named in [PARENT, "feat/product:shape", "feat/elsewhere:w4"] {
        let message = refused(&yard, REVIEW, named);
        assert!(
            message.contains(WAVE) && message.contains("names a parent already"),
            "{message}"
        );
    }
}

#[test]
fn a_parent_given_to_an_open_yard_log_with_another_base_branch_is_refused_naming_both() {
    let (yard, _parent) = nested();
    write(&yard, BUILD, &[]);
    let message = refused(&yard, REVIEW, PARENT);
    assert!(
        message.contains("`feat/w3`") && message.contains(&format!("`{PRODUCT}`")),
        "{message}"
    );
    assert!(message.contains("no later write changes"), "{message}");
}

#[test]
fn of_writes_that_would_open_a_wave_at_once_one_does_and_each_other_finds_it_open() {
    let (yard, _parent) = nested();
    // A read makes the lock of the wave's Yard Log, which has no Yard Log yet.
    yard.run(&["read", "--session", "s1"]);
    let held = yard.hold_lock(WAVE);
    let input = yard.scratch.home().join("wave.json");
    fs::write(&input, BUILD).unwrap();
    // One command, so that git's simulator is installed once, before any of them runs.
    let mut write = yard.scratch.command(Some(&yard.git), &yard.clock);
    write
        .args(["yard", "write", "--session", "s1", "--parent", PARENT])
        .args(["--format", "json", "--input"])
        .arg(&input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Held up together, most runs have one look before another writes; nothing forces that order,
    // and the outcome is the same in any.
    let writes: Vec<_> = (0..6).map(|_| write.spawn().unwrap()).collect();
    drop(held);
    let mut opened = 0;
    for write in writes {
        let written = document("write", &write.wait_with_output().unwrap());
        if written["outcome"] == "written" {
            opened += 1;
        } else {
            let (kind, message) = refusal(&written);
            assert_eq!(kind, "parent", "{message}");
            assert!(message.contains("names a parent already"), "{message}");
        }
    }
    assert_eq!(opened, 1);
    assert_eq!(yard.read("s1", &[])["revision"], 1);
}

#[test]
fn a_later_write_that_names_the_parent_and_adds_its_stage_is_refused() {
    let (yard, _parent) = opened_first();
    let message = refused(&yard, W4, PARENT);
    assert!(
        message.contains("`w4`") && message.contains("belongs to the Yard Log of"),
        "{message}"
    );
}

#[test]
fn a_wave_that_holds_a_stage_of_the_parent_s_stage_s_id_can_still_name_its_parent() {
    let (yard, _parent) = opened_first();
    write(&yard, W4, &[]);
    let (code, written) = write(&yard, W4, &["--parent", PARENT]);
    assert_eq!(code, Some(0), "{written}");
    assert!(root(&yard, WAVE).contains("\nparent:\n"));
}

#[test]
fn a_later_write_that_names_the_parent_puts_one_entry_for_the_passport() {
    let (mut yard, parent) = opened_first();
    let variables = connected("http://127.0.0.1:1");
    let args = ["write", "--session", "s1", "--parent", PARENT];
    let written = yard.run_with_under(&args, "[]", &pairs(&variables));
    assert_eq!(document("write", &written)["outcome"], "written");
    let entries = entries(&yard);
    assert_eq!(entries.len(), 1, "{entries:?}");
    let record = &entries[0]["record"];
    let (key, opened_by) = parent_keys(&mut yard, &parent);
    assert_eq!(record["record"], "root");
    assert_eq!(
        record["version"]["contents"]["parent"],
        json!({ "key": key, "openedBy": opened_by })
    );
}

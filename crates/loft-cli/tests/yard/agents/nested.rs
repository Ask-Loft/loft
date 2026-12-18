//! A wave's Yard Log nested under its parent's stage (the Feature "Nest a branch under a stage"):
//! the write that opens it with `--parent <branch>:<stage id>` records the parent and takes the
//! parent's branch as its base, a `--parent` that names nothing open is refused, and a write in
//! the wave that adds the parent's stage is refused.

use std::fs;

use serde_json::Value;
use software_plant::GitScenario;

use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document, on_head as on};

const PRODUCT: &str = "feat/product";
const WAVE: &str = "feat/w4";
const HEAD: &str = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";

/// The parent's plan: a stage for the wave, `w4`, and one of its own.
const PLAN: &str = r#"[
  {"id": "shape", "kind": "stage", "title": "Shape it", "status": "active"},
  {"id": "w4", "kind": "stage", "title": "Wave 4", "status": "planned"}
]"#;

const BUILD: &str = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;

/// A Yard on the wave's branch whose parent's Yard Log, of `feat/product`, lies in the worktree
/// `parent`, which git lists on that branch.
fn nested() -> (Yard, Scratch) {
    let mut yard = Yard::on(WAVE);
    let parent = Scratch::empty();
    yard.git = on(PRODUCT);
    yard.write("s1", PLAN, &["--tree", &path(&parent)]);
    yard.git = wave_git(&yard, &parent);
    (yard, parent)
}

/// git as the wave's worktree sees it: on the wave's branch, cut from another wave, with the
/// parent's worktree on `feat/product`.
fn wave_git(yard: &Yard, parent: &Scratch) -> GitScenario {
    on(WAVE)
        .cut_from("feat/w3")
        .with_worktree(&path(parent), HEAD, Some(PRODUCT))
        .with_worktree(&path(&yard.scratch), HEAD, Some(WAVE))
}

fn path(scratch: &Scratch) -> String {
    scratch.0.canonicalize().unwrap().display().to_string()
}

/// `loft yard write` of `batch` as session s1, with `extra`: its exit status and document.
fn write(yard: &Yard, batch: &str, extra: &[&str]) -> (Option<i32>, Value) {
    let mut args = vec!["write", "--session", "s1"];
    args.extend_from_slice(extra);
    let output = yard.run_with(&args, batch);
    (output.status.code(), document("write", &output))
}

fn root(yard: &Yard, branch: &str) -> String {
    fs::read_to_string(yard.folder(branch).join("yardlog.yaml")).unwrap()
}

/// The parent's Yard Log key and its stage `w4`'s key, as a read in `parent` gives them.
fn parent_keys(yard: &mut Yard, parent: &Scratch) -> (String, String) {
    let wave = std::mem::replace(&mut yard.git, on(PRODUCT));
    let read = yard.read("s1", &["--tree", &path(parent)]);
    yard.git = wave;
    let stage = read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|stage| stage["id"] == "w4")
        .unwrap();
    (
        read["yardLog"]["key"].as_str().unwrap().to_owned(),
        stage["key"].as_str().unwrap().to_owned(),
    )
}

/// The one error of a refused write: its kind and its message.
fn refusal(written: &Value) -> (&str, &str) {
    let error = &written["errors"][0];
    (
        error["kind"].as_str().unwrap(),
        error["message"].as_str().unwrap(),
    )
}

#[test]
fn a_wave_opened_with_parent_records_the_parent_and_takes_the_parent_s_branch_as_its_base() {
    let (mut yard, parent) = nested();
    let before = snapshot(&parent.0);
    let parent_arg = format!("{PRODUCT}:w4");
    let (code, written) = write(&yard, BUILD, &["--parent", &parent_arg]);
    assert_eq!(code, Some(0), "{written}");
    let (key, opened_by) = parent_keys(&mut yard, &parent);
    let root = root(&yard, WAVE);
    assert!(root.contains(&format!("base: \"{PRODUCT}\"\n")), "{root}");
    let link = format!("parent:\n  key: {key}\n  openedBy: {opened_by}\n");
    assert!(root.contains(&link), "{root}");
    assert!(
        snapshot(&parent.0) == before,
        "the parent's Yard Log changed"
    );
}

#[test]
fn the_parent_s_yard_log_is_found_under_the_wave_s_own_yard_folder_where_no_worktree_is_on_its_branch()
 {
    let mut yard = Yard::on(WAVE);
    yard.git = on(PRODUCT);
    yard.write("s1", PLAN, &[]);
    yard.git = on(WAVE);
    let parent_arg = format!("{PRODUCT}:w4");
    let (code, written) = write(&yard, BUILD, &["--parent", &parent_arg]);
    assert_eq!(code, Some(0), "{written}");
    assert!(root(&yard, WAVE).contains("\nparent:\n"));
}

#[test]
fn a_wave_opened_without_parent_records_no_parent() {
    let (yard, _parent) = nested();
    let (code, _) = write(&yard, BUILD, &[]);
    assert_eq!(code, Some(0));
    let root = root(&yard, WAVE);
    assert!(!root.contains("parent"), "{root}");
    assert!(root.contains("base: \"feat/w3\"\n"), "{root}");
}

#[test]
fn a_parent_given_to_a_write_to_an_open_yard_log_is_refused_and_writes_nothing() {
    let (yard, _parent) = nested();
    write(&yard, BUILD, &[]);
    let before = snapshot(&yard.scratch.0);
    let parent_arg = format!("{PRODUCT}:w4");
    let (code, written) = write(&yard, BUILD, &["--parent", &parent_arg]);
    assert_eq!(code, Some(1));
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(message.contains("already open"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_parent_whose_branch_has_no_yard_log_or_no_such_stage_is_refused_naming_it() {
    let (yard, _parent) = nested();
    let before = snapshot(&yard.scratch.0);
    let (code, written) = write(&yard, BUILD, &["--parent", "feat/elsewhere:w4"]);
    assert_eq!(code, Some(1));
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(message.contains("feat/elsewhere"), "{message}");
    let (code, written) = write(&yard, BUILD, &["--parent", "feat/product:w9"]);
    assert_eq!(code, Some(1));
    let (_, message) = refusal(&written);
    assert!(
        message.contains("`w9`") && message.contains(PRODUCT),
        "{message}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_parent_whose_yard_log_is_closed_is_refused() {
    let (mut yard, parent) = nested();
    let wave = std::mem::replace(&mut yard.git, on(PRODUCT));
    yard.run(&["close", "--session", "s1", "--tree", &path(&parent)]);
    yard.git = wave;
    let parent_arg = format!("{PRODUCT}:w4");
    let (code, written) = write(&yard, BUILD, &["--parent", &parent_arg]);
    assert_eq!(code, Some(1));
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(message.contains("closed"), "{message}");
}

#[test]
fn parent_and_base_are_not_given_together() {
    let (yard, _parent) = nested();
    let output = yard.run_with(
        &[
            "write",
            "--session",
            "s1",
            "--parent",
            "feat/product:w4",
            "--base",
            "develop",
        ],
        BUILD,
    );
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_write_in_a_wave_that_adds_the_parent_s_stage_is_refused_and_another_stage_is_written() {
    let (yard, _parent) = nested();
    let parent_arg = format!("{PRODUCT}:w4");
    write(&yard, BUILD, &["--parent", &parent_arg]);
    let before = snapshot(&yard.scratch.0);
    let stage = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4", "status": "active"}]"#;
    let (code, written) = write(&yard, stage, &[]);
    assert_eq!(code, Some(1));
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(
        message.contains("`w4`") && message.contains(PRODUCT),
        "{message}"
    );
    assert!(message.contains("belongs to the Yard Log of"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    let other = r#"[{"id": "review", "kind": "stage", "title": "Review"}]"#;
    assert_eq!(write(&yard, other, &[]).0, Some(0));
}

#[test]
fn the_write_that_opens_a_wave_and_adds_the_parent_s_stage_is_refused() {
    let (yard, _parent) = nested();
    let parent_arg = format!("{PRODUCT}:w4");
    let stage = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4"}]"#;
    let (code, written) = write(&yard, stage, &["--parent", &parent_arg]);
    assert_eq!(code, Some(1));
    assert_eq!(refusal(&written).0, "parent");
    assert!(!yard.folder(WAVE).exists());
}

#[test]
fn where_the_parent_s_yard_log_is_not_found_a_wave_s_write_is_not_refused_for_it() {
    let (mut yard, parent) = nested();
    let parent_arg = format!("{PRODUCT}:w4");
    write(&yard, BUILD, &["--parent", &parent_arg]);
    fs::remove_dir_all(parent.0.join(".yard")).unwrap();
    yard.git = wave_git(&yard, &parent);
    let stage = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4"}]"#;
    assert_eq!(write(&yard, stage, &[]).0, Some(0));
}

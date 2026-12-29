//! A wave's Yard Log nested under its parent's stage (the Feature "Nest a branch under a stage"):
//! the write that opens it with `--parent <branch>:<stage id>` records the parent and takes the
//! parent's branch as its base, a `--parent` that names nothing open, or an Assembly's branch, is
//! refused, and a write in the wave that adds the parent's stage is refused.

use std::fs;

use serde_json::Value;
use software_plant::GitScenario;
use yardlog::Format;

use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{HEAD, Yard, block, document, on_head as on};

const PRODUCT: &str = "feat/product";
const WAVE: &str = "feat/w4";
/// `--parent` naming the parent's stage `w4`.
const PARENT: &str = "feat/product:w4";

/// The parent's plan: a stage for the wave, `w4`, and one of its own.
const PLAN: &str = r#"[
  {"id": "shape", "kind": "stage", "title": "Shape it", "status": "active"},
  {"id": "w4", "kind": "stage", "title": "Wave 4", "status": "planned"}
]"#;

const BUILD: &str = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;

/// A batch that adds a stage of the parent's stage's id, `w4`.
const W4: &str = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4"}]"#;

/// The parent's agent, whose working stage lies in the parent's worktree; the wave's agent, `s1`,
/// works in the wave's.
const PARENT_AGENT: &str = "s0";

/// A Yard on the wave's branch whose parent's Yard Log, of `feat/product`, lies in the worktree
/// `parent`, which git lists on that branch.
fn nested() -> (Yard, Scratch) {
    let mut yard = Yard::on(WAVE);
    let parent = Scratch::empty();
    yard.git = on(PRODUCT);
    yard.write(PARENT_AGENT, PLAN, &["--tree", &path(&parent)]);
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

/// What `run` gives with git as the parent's worktree sees it, on `feat/product`.
fn in_parent<T>(yard: &mut Yard, run: impl FnOnce(&Yard) -> T) -> T {
    let wave = std::mem::replace(&mut yard.git, on(PRODUCT));
    let given = run(yard);
    yard.git = wave;
    given
}

/// The parent's Yard Log key and its stage `w4`'s key, as a read in `parent` gives them.
fn parent_keys(yard: &mut Yard, parent: &Scratch) -> (String, String) {
    let read = in_parent(yard, |yard| yard.read("s1", &["--tree", &path(parent)]));
    let key = |value: &Value| value["key"].as_str().unwrap().to_owned();
    (key(&read["yardLog"]), key(block(&read, "w4")))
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
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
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
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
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
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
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
    in_parent(&mut yard, |yard| {
        yard.run(&["close", "--session", PARENT_AGENT, "--tree", &path(&parent)])
    });
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
    assert_eq!(code, Some(1));
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(message.contains("closed"), "{message}");
}

#[test]
fn a_parent_whose_yard_log_the_merge_closed_is_refused_and_opens_no_wave_yard_log() {
    let (mut yard, parent) = nested();
    let parent_root = format!(".yard/{PRODUCT}/yardlog.yaml");
    let recorded = fs::read_to_string(parent.0.join(&parent_root)).unwrap();
    assert!(recorded.contains("base: \"develop\"\n"), "{recorded}");
    assert!(!recorded.contains("closed:"), "{recorded}");
    yard.git = yard.git.clone().holding("develop", &parent_root, "2222222");
    let before = snapshot(&yard.scratch.0);
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(
        message.contains("closed by the merge") && message.contains(PRODUCT),
        "{message}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert!(
        !yard.folder(WAVE).exists(),
        "the wave's Yard Log was opened"
    );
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
            PARENT,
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
    write(&yard, BUILD, &["--parent", PARENT]);
    let before = snapshot(&yard.scratch.0);
    let (code, written) = write(&yard, W4, &[]);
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
    let (code, written) = write(&yard, W4, &["--parent", PARENT]);
    assert_eq!(code, Some(1));
    assert_eq!(refusal(&written).0, "parent");
    assert!(!yard.folder(WAVE).exists());
}

#[test]
fn where_the_parent_s_yard_log_is_not_found_a_wave_s_write_is_not_refused_for_it() {
    let (yard, parent) = nested();
    write(&yard, BUILD, &["--parent", PARENT]);
    fs::remove_dir_all(parent.0.join(".yard")).unwrap();
    assert_eq!(write(&yard, W4, &[]).0, Some(0));
}

/// The root of the parent's Yard Log in `parent`, rewritten by `change`.
fn spoil_parent(parent: &Scratch, change: impl FnOnce(String) -> String) {
    let root = parent.0.join(".yard").join(PRODUCT).join("yardlog.yaml");
    let held = fs::read_to_string(&root).unwrap();
    fs::write(&root, change(held)).unwrap();
}

#[test]
fn a_parent_whose_yard_log_cannot_be_read_or_is_newer_is_refused_naming_it() {
    let (yard, parent) = nested();
    let before = snapshot(&yard.scratch.0);
    spoil_parent(&parent, |root| format!("<<<<<<< ours\n{root}"));
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(
        message.contains("cannot be read") && message.contains(PRODUCT),
        "{message}"
    );
    spoil_parent(&parent, |root| {
        root.replacen("<<<<<<< ours\n", "", 1).replacen(
            &Format::CURRENT.to_string(),
            "yardlog/9",
            1,
        )
    });
    let (code, written) = write(&yard, BUILD, &["--parent", PARENT]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(
        message.contains("newer") && message.contains("yardlog/9"),
        "{message}"
    );
    let (code, written) = write(&yard, BUILD, &["--parent", "../x:w4"]);
    assert_eq!(code, Some(1), "{written}");
    assert_eq!(refusal(&written).0, "parent");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_wave_s_write_is_not_refused_for_a_parent_whose_yard_log_cannot_be_read() {
    let (yard, parent) = nested();
    write(&yard, BUILD, &["--parent", PARENT]);
    spoil_parent(&parent, |root| format!("<<<<<<< ours\n{root}"));
    let review = r#"[{"id": "review", "kind": "stage", "title": "Review"}]"#;
    assert_eq!(write(&yard, review, &[]).0, Some(0));
    assert_eq!(write(&yard, W4, &[]).0, Some(0));
}

#[test]
fn a_parent_naming_an_assembly_s_branch_is_refused_naming_the_start_of_a_sub_assembly() {
    let mut yard = Yard::on(WAVE);
    let parent = Scratch::empty();
    yard.git = on(PRODUCT);
    let tree = path(&parent);
    let started = yard.run(&[
        "assembly",
        "start",
        "--session",
        PARENT_AGENT,
        "--tree",
        &tree,
    ]);
    assert!(started.status.success());
    yard.git = wave_git(&yard, &parent);
    let before = (snapshot(&yard.scratch.0), snapshot(&parent.0));
    let (code, written) = write(&yard, BUILD, &["--parent", "feat/product:order"]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(
        message.contains("an Assembly splits only into sub-assemblies"),
        "{message}"
    );
    assert!(
        message.contains("`loft yard assembly start --parent"),
        "{message}"
    );
    assert!(message.contains(PRODUCT), "{message}");
    let after = (snapshot(&yard.scratch.0), snapshot(&parent.0));
    assert!(after == before, "a file changed");
    assert!(
        !yard.folder(WAVE).exists(),
        "the wave's Yard Log was opened"
    );
}

#[test]
fn a_parent_naming_the_write_s_own_branch_is_refused_without_waiting_on_its_own_lock() {
    let (yard, _parent) = nested();
    // A folder left under the branch's name, holding no Yard Log.
    fs::create_dir_all(yard.folder(WAVE)).unwrap();
    let own = format!("{WAVE}:w4");
    let (code, written) = write(&yard, BUILD, &["--parent", &own]);
    assert_eq!(code, Some(1), "{written}");
    let (kind, message) = refusal(&written);
    assert_eq!(kind, "parent");
    assert!(message.contains(WAVE), "{message}");
}

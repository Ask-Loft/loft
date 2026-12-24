//! A wave's Yard Log nested under its parent's stage (the Feature "Nest a branch under a stage"):
//! the write that opens it with `--parent <branch>:<stage id>` records the parent and takes the
//! parent's branch as its base, a later write records it where that is the base already, a
//! `--parent` that names nothing open is refused, and a write in the wave that adds the parent's
//! stage is refused.

use std::fs;
use std::process::Stdio;

use loft_ports::lock;
use serde_json::{Value, json};
use software_plant::GitScenario;
use yardlog::Format;

use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{HEAD, Yard, block, document, on_head as on};
use crate::yard::connected::mode::{connected, entries, pairs};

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

/// A batch that adds a second stage of the wave's own.
const REVIEW: &str = r#"[{"id": "review", "kind": "stage", "title": "Review"}]"#;

/// A batch that adds a stage of the parent's stage's id, `w4`.
const W4: &str = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4"}]"#;

/// A Yard on the wave's branch, cut from another wave, whose parent's Yard Log, of `feat/product`,
/// lies in the worktree `parent`, which git lists on that branch, written by a session of its own.
fn nested() -> (Yard, Scratch) {
    let mut yard = Yard::on(WAVE);
    let parent = Scratch::empty();
    yard.git = on(PRODUCT);
    yard.write("s0", PLAN, &["--tree", &path(&parent)]);
    yard.git = wave_git(&yard, &parent, "feat/w3");
    (yard, parent)
}

/// git as the wave's worktree sees it: on the wave's branch, cut from `cut_from`, with the
/// parent's worktree on `feat/product`.
fn wave_git(yard: &Yard, parent: &Scratch, cut_from: &str) -> GitScenario {
    on(WAVE)
        .cut_from(cut_from)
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
    let locks = yard.scratch.0.join(".git/yard");
    let held = lock::lock(&locks.join("feat%2Fw4.lock")).unwrap();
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
        yard.run(&["close", "--session", "s1", "--tree", &path(&parent)])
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

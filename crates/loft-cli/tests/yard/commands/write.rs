//! `loft yard write` as a process: what it prints for a batch applied whole or refused whole,
//! the submission it opens, and its refusals of a batch with nothing to send, a detached HEAD
//! and a batch based on a stale revision; and that a wave's write waits for its parent's Yard Log
//! holding no lock of its own. What a batch does to Yard Log is tested in `yardlog` and
//! `yardlog-store`.

use std::fs;

use loft_ports::lock;
use serde_json::{Value, json};

use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, EPOCH_TEXT, HEAD, Yard, block, document, on_head};
use crate::common::{Scratch, eventually, stderr};

#[test]
fn an_applied_batch_raises_the_revision_by_one_and_gives_the_key_of_each_block_it_wrote() {
    let yard = Yard::new();
    let written = yard.write("s1", ASK, &[]);
    assert_eq!(written["revision"], 1);
    let blocks = written["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[1]["id"], "q1");
    let read = yard.read("s1", &[]);
    assert_eq!(block(&read, "q1")["key"], blocks[1]["key"]);
    assert_eq!(yard.write("s1", ASK, &[])["revision"], 2);
}

#[test]
fn a_batch_with_an_invalid_block_changes_no_file_and_names_the_block_and_the_field() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let before = snapshot(&yard.scratch.0);
    let bad = r#"[{"id": "n2", "kind": "note", "stage": "shape", "markdown": "ok"},
                  {"id": "q2", "kind": "question", "stage": "shape", "prompt": "Which?",
                   "header": "Pick", "options": [{"label": "Only"}]}]"#;
    let output = yard.run_with(&["write", "--session", "s1"], bad);
    let refused = document("write", &output);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["outcome"], "refused");
    assert_eq!(refused["revision"], 1);
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("`q2`") && message.contains("`options`"),
        "{message}"
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_batch_sent_opens_a_submission_of_its_asked_blocks_with_the_key_loft_mints() {
    let yard = Yard::new();
    let written = yard.write("s1", ASK, &["--send"]);
    let submission = written["submission"].as_str().unwrap();
    let read = yard.read("s1", &[]);
    let open = &read["submissions"][0]["open"][0];
    assert_eq!(open["key"], submission);
    assert_eq!(open["blocks"], json!([block(&read, "q1")["key"]]));
    assert_eq!(open["sent"]["at"], EPOCH_TEXT);
    assert_eq!(open["sent"]["by"]["session"], "s1");
    assert_eq!(read["submissions"][0]["agent"]["session"], "s1");
}

#[test]
fn a_batch_sent_with_nothing_to_send_is_refused_and_changes_no_file() {
    let yard = Yard::new();
    let note = r#"[{"id": "s", "kind": "stage", "title": "Only a stage"}]"#;
    let output = yard.run_with(&["write", "--session", "s1", "--send"], note);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        document("write", &output)["errors"][0]["kind"],
        "nothing-to-send"
    );
    assert!(!yard.scratch.0.join(".yard").exists());
}

#[test]
fn a_write_on_a_detached_head_is_refused_and_writes_nothing_under_yard() {
    let mut yard = Yard::new();
    yard.git = yard.git.clone().detached();
    let output = yard.run_with(&["write", "--session", "s1"], ASK);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("belongs to a branch"),
        "{}",
        stderr(&output)
    );
    assert_eq!(document("write", &output)["errors"][0]["kind"], "detached");
    assert!(!yard.scratch.0.join(".yard").exists());
}

#[test]
fn a_batch_that_changes_a_block_changed_since_its_base_is_refused_with_its_current_version() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "One"}]"#;
    yard.write("s2", note, &[]);
    let before = snapshot(&yard.scratch.0);
    let rewrite = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "Two"}]"#;
    let output = yard.run_with(&["write", "--session", "s1", "--based-on", "1"], rewrite);
    let refused = document("write", &output);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "stale");
    assert_eq!(refused["revision"], 2);
    assert_eq!(refused["stale"][0]["id"], "n1");
    assert_eq!(refused["stale"][0]["version"]["body"]["markdown"], "One");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

const PRODUCT: &str = "feat/product";
const WAVE: &str = "feat/w4";
/// The parent's plan: a stage for the wave, `w4`.
const PLAN: &str = r#"[{"id": "w4", "kind": "stage", "title": "Wave 4"}]"#;
const BUILD: &str = r#"[{"id": "build", "kind": "stage", "title": "Build"}]"#;

/// A Yard on the wave's branch, whose own worktree holds the parent's Yard Log too.
fn wave() -> Yard {
    let mut yard = Yard::on(WAVE);
    yard.git = on_head(PRODUCT);
    yard.write("s0", PLAN, &[]);
    yard.git = on_head(WAVE).cut_from(PRODUCT);
    yard
}

/// Starts a write of `batch` with `extra` on the wave's branch while another holds the parent's
/// Yard Log, and once it waits for that one, finds the wave's own Yard Log free and reads it;
/// then lets the parent's go, and gives what the write printed.
///
/// The write looks for the parent's Yard Log first in the worktree on its branch, whose folder
/// is empty here, so the lock's file it makes there says that the lock held is what it takes next.
fn written_beside_a_write_of_the_parent(yard: &mut Yard, batch: &str, extra: &[&str]) -> Value {
    let beside = Scratch::empty();
    let there = beside.0.canonicalize().unwrap();
    fs::create_dir_all(there.join(".yard").join(PRODUCT)).unwrap();
    yard.git = (yard.git.clone()).with_worktree(there.to_str().unwrap(), HEAD, Some(PRODUCT));
    let input = yard.scratch.home().join("wave.json");
    fs::write(&input, batch).unwrap();
    let args = [
        "write",
        "--session",
        "s1",
        "--input",
        input.to_str().unwrap(),
    ];
    let held = yard.hold_lock(PRODUCT);
    let write = yard.spawn(&[&args, extra].concat());
    let looked = there.join(".git/yard/feat%2Fproduct.lock");
    assert!(eventually(|| looked.exists()), "no look for the parent");
    let own = yard.scratch.0.join(".git/yard/feat%2Fw4.lock");
    assert!(!lock::is_held(&own).unwrap(), "the wave's lock is held");
    yard.read("s2", &[]);
    drop(held);
    document("write", &write.wait_with_output().unwrap())
}

#[test]
fn a_write_that_names_its_parent_waits_for_the_parent_s_yard_log_with_its_own_free() {
    let mut yard = wave();
    let named = ["--parent", "feat/product:w4"];
    let written = written_beside_a_write_of_the_parent(&mut yard, BUILD, &named);
    assert_eq!(written["outcome"], "written", "{written}");
    let root = fs::read_to_string(yard.folder(WAVE).join("yardlog.yaml")).unwrap();
    assert!(root.contains("\nparent:\n"), "{root}");
}

#[test]
fn a_wave_s_write_that_adds_a_stage_waits_for_the_parent_s_yard_log_with_its_own_free() {
    let mut yard = wave();
    yard.write("s1", BUILD, &["--parent", "feat/product:w4"]);
    let refused = written_beside_a_write_of_the_parent(&mut yard, PLAN, &[]);
    assert_eq!(refused["errors"][0]["kind"], "parent", "{refused}");
}

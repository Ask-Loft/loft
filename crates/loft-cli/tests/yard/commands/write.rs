//! `loft yard write` as a process: what it prints for a batch applied whole or refused whole,
//! the submission it opens, and its refusals of a batch with nothing to send, a detached HEAD
//! and a batch based on a stale revision. What a batch does to Yard Log is tested in `yardlog`
//! and `yardlog-store`.

use serde_json::json;

use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{ASK, EPOCH_TEXT, Yard, block, document};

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

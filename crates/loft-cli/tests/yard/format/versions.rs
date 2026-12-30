//! Yard Log across format versions, as a process: one in `yardlog/1`, as a released `loft`
//! wrote it, read as it is, upgraded whole to the current format by a write while it is open,
//! left in `yardlog/1` once closed, the fields `yardlog/2` adds written only in `yardlog/2` or
//! later, and the cycle and the review `yardlog/4` adds written only in `yardlog/4` or later.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, BRANCH, Yard, block, merged, on_head as on};
use crate::yard::assembly::endings::{merged_by, read_at};
use crate::yard::assembly::{started, started_with};

/// The format this `loft` writes.
const CURRENT: &str = "yardlog/5";

/// The root file of Yard Log in `folder`.
fn root(folder: &Path) -> String {
    fs::read_to_string(folder.join("yardlog.yaml")).unwrap()
}

/// Whether `folder`'s root is written in the current format.
fn is_current(folder: &Path) -> bool {
    root(folder).starts_with(&format!("format: {CURRENT}\n"))
}

/// [`ASK`] written in `yardlog/1`.
fn older() -> Yard {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    yard.reformat(BRANCH, "yardlog/1");
    yard
}

/// The id and key of every block a read gives, in order.
fn keys(read: &Value) -> Vec<(String, String)> {
    read["stages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|stage| {
            let blocks = stage["blocks"].as_array().unwrap().clone();
            std::iter::once((stage["id"].clone(), stage["key"].clone())).chain(
                blocks
                    .into_iter()
                    .map(|block| (block["id"].clone(), block["key"].clone())),
            )
        })
        .map(|(id, key)| {
            (
                id.as_str().unwrap().to_owned(),
                key.as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn yard_log_in_the_first_format_reads_with_every_record_and_names_its_format() {
    let yard = older();
    let read = yard.read("s1", &[]);
    assert_eq!(read["yardLog"]["format"], "yardlog/1");
    assert_eq!(
        block(&read, "q1")["version"]["body"]["prompt"],
        "Which shelf?"
    );
    assert_eq!(read["leftOut"], Value::Null);
}

#[test]
fn a_write_to_open_yard_log_in_the_first_format_upgrades_it_whole_and_names_the_format_it_left() {
    let yard = older();
    let before = yard.read("s1", &[]);
    let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "Kept."}]"#;
    let written = yard.write("s1", note, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/1");
    assert!(is_current(&yard.folder(BRANCH)));
    let after = yard.read("s1", &[]);
    assert_eq!(after["yardLog"]["format"], CURRENT);
    assert_eq!(after["yardLog"]["key"], before["yardLog"]["key"]);
    let mut kept = keys(&after);
    kept.retain(|(id, _)| id != "n1");
    assert_eq!(kept, keys(&before));
    assert_eq!(
        block(&after, "q1")["version"],
        block(&before, "q1")["version"]
    );
    let again = yard.write("s1", note, &[]);
    assert_eq!(again["upgradedFrom"], Value::Null);
}

#[test]
fn a_plan_s_pre_approval_and_a_view_s_state_root_are_written_in_the_second_format_or_later() {
    let yard = Yard::with_spec();
    yard.write("s1", ASK, &[]);
    yard.reformat("feature", "yardlog/1");
    let batch = r#"[
      {"id": "p1", "kind": "plan", "stage": "shape", "title": "Build it", "markdown": "Steps.",
       "preapprovesSpecEdits": true},
      {"id": "v1", "kind": "loft", "stage": "shape", "view": "spec-change"}
    ]"#;
    let written = yard.write("s1", batch, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/1", "{written}");
    let folder = yard.folder("feature");
    assert!(is_current(&folder));
    let stages: String = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(stages.contains("preapprovesSpecEdits: true"), "{stages}");
    assert!(stages.contains("stateRoot:"), "{stages}");
}

#[test]
fn an_open_assembly_in_the_third_format_is_upgraded_by_its_next_write_and_stays_as_it_was() {
    let yard = started();
    yard.reformat(BRANCH, "yardlog/3");
    let before = yard.read("s1", &[]);
    assert_eq!(before["yardLog"]["format"], "yardlog/3");
    let review = r#"[{"id": "read", "kind": "task", "stage": "order", "title": "Read it",
                      "type": "review"}]"#;
    let written = yard.write("s1", review, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/3", "{written}");
    assert!(is_current(&yard.folder(BRANCH)));
    let after = yard.read("s1", &[]);
    assert_eq!(block(&after, "read")["version"]["body"]["type"], "review");
    let assembly = &after["yardLog"]["assembly"];
    assert!(assembly.is_object(), "{after}");
    assert_eq!(assembly, &before["yardLog"]["assembly"]);
}

#[test]
fn the_cycle_a_version_of_a_task_records_is_written_in_the_fourth_format_or_later() {
    let yard = started_with(Yard::with_spec());
    yard.reformat("feature", "yardlog/3");
    let batch = r#"[{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "open",
                     "serves": ["00000000-0000-4000-8000-00000000002b"]}]"#;
    let written = yard.write("s1", batch, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/3", "{written}");
    let folder = yard.folder("feature");
    assert!(is_current(&folder), "{}", root(&folder));
    let stages: String = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(stages.contains("cycle: "), "{stages}");
}

#[test]
fn a_write_to_open_plain_yard_log_in_the_second_format_upgrades_it_and_leaves_it_plain() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    yard.reformat(BRANCH, "yardlog/2");
    let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "Kept."}]"#;
    let written = yard.write("s1", note, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/2", "{written}");
    let folder = yard.folder(BRANCH);
    assert!(is_current(&folder), "{}", root(&folder));
    assert!(!root(&folder).contains("assembly:"), "{}", root(&folder));
}

/// The Reading List's tree with closed Yard Log of [`BRANCH`] in `yardlog/1`, on that branch.
fn closed_older() -> Yard {
    let mut yard = merged();
    yard.git = on(BRANCH);
    yard.reformat(BRANCH, "yardlog/1");
    yard
}

#[test]
fn reading_closed_yard_log_in_the_first_format_changes_no_file() {
    let yard = closed_older();
    let before = snapshot(&yard.scratch.0);
    let read = yard.read("s1", &[]);
    assert_eq!(read["yardLog"]["format"], "yardlog/1");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn reading_a_closed_assembly_in_the_third_format_records_its_merge_and_keeps_that_format() {
    let mut yard = started();
    assert!(yard.run(&["close", "--session", "s1"]).status.success());
    yard.reformat(BRANCH, "yardlog/3");
    merged_by(&mut yard, "6e6e6e6", EPOCH + 900);
    let read = read_at(&mut yard, 1_000);
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["merged"]["commit"], "6e6e6e6", "{assembly}");
    assert_eq!(read["yardLog"]["format"], "yardlog/3");
    let root = root(&yard.folder(BRANCH));
    assert!(root.starts_with("format: yardlog/3\n"), "{root}");
}

#[test]
fn recording_a_publish_in_closed_yard_log_in_the_first_format_keeps_that_format() {
    let mut yard = closed_older();
    yard.git = on("develop");
    let output = yard.run(&[
        "published",
        "--branch",
        BRANCH,
        "--session",
        "s2",
        "--note",
        "Published.",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert!(root(&yard.folder(BRANCH)).starts_with("format: yardlog/1\n"));
    yard.git = on(BRANCH);
    let read = yard.read("s1", &[]);
    assert_eq!(read["yardLog"]["format"], "yardlog/1");
    assert_eq!(
        block(&read, "published")["version"]["body"]["view"],
        "publish"
    );
}

#[test]
fn an_answer_to_open_yard_log_in_the_first_format_writes_it_in_the_current_one() {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    yard.reformat(BRANCH, "yardlog/1");
    yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
    assert!(is_current(&yard.folder(BRANCH)));
    assert_eq!(
        block(&yard.read("s1", &[]), "q1")["answer"]["labels"],
        serde_json::json!(["Top"])
    );
}

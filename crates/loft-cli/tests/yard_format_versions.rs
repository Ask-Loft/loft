//! Yard Log across format versions, as a process: one in `yardlog/1`, as a released `loft`
//! wrote it, read as it is, upgraded whole to `yardlog/2` by a write while it is open, left in
//! `yardlog/1` once closed, and the fields `yardlog/2` adds written only in `yardlog/2`.

use std::fs;
use std::path::Path;

use serde_json::Value;
use software_plant::GitScenario;

use crate::snapshot::snapshot;
use crate::yard::{ASK, BRANCH, HEAD, Yard, block};

/// The root file of Yard Log in `folder`.
fn root(folder: &Path) -> String {
    fs::read_to_string(folder.join("yardlog.yaml")).unwrap()
}

/// Makes Yard Log of `branch` over as a `loft` that writes `yardlog/1` wrote it.
fn first_format(yard: &Yard, branch: &str) {
    let path = yard.folder(branch).join("yardlog.yaml");
    let text = root(&yard.folder(branch));
    assert!(text.starts_with("format: yardlog/2\n"), "{text}");
    fs::write(path, text.replacen("yardlog/2", "yardlog/1", 1)).unwrap();
}

/// [`ASK`] written in `yardlog/1`.
fn older() -> Yard {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    first_format(&yard, BRANCH);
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
    assert!(root(&yard.folder(BRANCH)).starts_with("format: yardlog/2\n"));
    let after = yard.read("s1", &[]);
    assert_eq!(after["yardLog"]["format"], "yardlog/2");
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
fn a_plan_s_pre_approval_and_a_view_s_state_root_are_written_in_the_second_format() {
    let yard = Yard::with_spec();
    yard.write("s1", ASK, &[]);
    first_format(&yard, "feature");
    let batch = r#"[
      {"id": "p1", "kind": "plan", "stage": "shape", "title": "Build it", "markdown": "Steps.",
       "preapprovesSpecEdits": true},
      {"id": "v1", "kind": "loft", "stage": "shape", "view": "spec-change"}
    ]"#;
    let written = yard.write("s1", batch, &[]);
    assert_eq!(written["upgradedFrom"], "yardlog/1", "{written}");
    let folder = yard.folder("feature");
    assert!(root(&folder).starts_with("format: yardlog/2\n"));
    let stages: String = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect();
    assert!(stages.contains("preapprovesSpecEdits: true"), "{stages}");
    assert!(stages.contains("stateRoot:"), "{stages}");
}

/// A repository on `branch` whose HEAD is [`HEAD`], with the person named.
fn on(branch: &str) -> GitScenario {
    GitScenario::clean_on(branch)
        .base("HEAD", HEAD)
        .with_config("user.name", "Ada Reader")
        .with_config("user.email", "ada@example.com")
}

/// The Reading List's tree with closed Yard Log of [`BRANCH`] in `yardlog/1`.
fn closed_older() -> Yard {
    let mut yard = Yard::with_spec();
    yard.git = on(BRANCH);
    yard.write("s1", ASK, &[]);
    yard.run(&["close", "--session", "s1"]);
    first_format(&yard, BRANCH);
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

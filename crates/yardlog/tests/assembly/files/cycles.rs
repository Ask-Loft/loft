//! The cycle a version of an Assembly's task records in its stage's file: refused on any other
//! block's version, on a cycle the Assembly does not hold and in `yardlog/3`, and absent from the
//! versions an older format wrote.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::YardLog;
use yardlog::codec::{ROOT, stage_file};

use super::{files, started, write};
use crate::common::{context, handle, main_agent};

/// The files of an Assembly's Yard Log holding the task `t1` and the note `n1` at Intent, the name
/// of their stage's file, and the key of the note's version.
fn a_task_and_a_note() -> (BTreeMap<String, String>, String, String) {
    let mut log = started();
    let batch = json!([
        {"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "open"},
        {"id": "n1", "kind": "note", "stage": "order", "title": "n1", "markdown": "Noted."}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 5));
    let order = log
        .root
        .stages
        .iter()
        .find(|stage| stage.id == handle("order"));
    let note = log.find(&handle("n1")).unwrap().versions[0].key;
    (
        files(&log),
        stage_file(order.unwrap().key),
        note.to_string(),
    )
}

/// What reading `written` refuses: its file, its line and its message.
pub fn refused(written: &BTreeMap<String, String>) -> (String, Option<usize>, String) {
    let error = YardLog::read(written[ROOT].as_bytes(), |name| {
        written.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap_err();
    let line = error.error.position.map(|position| position.line);
    (error.file, line, error.error.message)
}

#[test]
fn a_cycle_on_a_version_of_a_block_other_than_a_task_is_refused_at_its_line() {
    let (mut written, order, note) = a_task_and_a_note();
    let text = written[&order].clone();
    let task_s = text
        .lines()
        .find(|line| line.trim_start().starts_with("cycle: "));
    let cycle = task_s.unwrap().trim_start().to_owned();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let at = lines
        .iter()
        .position(|line| line.ends_with(&format!("- key: {note}")));
    let at = at.unwrap() + 1;
    let indent = " ".repeat(lines[at - 1].find("key").unwrap());
    lines.insert(at, format!("{indent}{cycle}"));
    written.insert(order.clone(), format!("{}\n", lines.join("\n")));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, Some(at + 1)), "{message}");
    assert!(message.contains("`cycle`"), "{message}");
}

#[test]
fn a_cycle_that_names_no_cycle_of_the_assembly_is_refused_at_its_line() {
    let (mut written, order, _) = a_task_and_a_note();
    let text = written[&order].clone();
    let task_s = text
        .lines()
        .position(|line| line.trim_start().starts_with("cycle: "));
    let at = task_s.unwrap();
    let absent = "01a1646f-0000-7000-8000-000000000000";
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .map(|(index, line)| {
            if index == at {
                format!("{}cycle: {absent}", &line[..line.find("cycle").unwrap()])
            } else {
                line.to_owned()
            }
        })
        .collect();
    written.insert(order.clone(), format!("{}\n", lines.join("\n")));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, Some(at + 1)), "{message}");
    assert!(message.contains(absent), "{message}");
}

#[test]
fn a_cycle_in_yard_log_of_the_third_format_is_refused_at_its_line() {
    let (mut written, order, _) = a_task_and_a_note();
    let root = written[ROOT].replacen("format: yardlog/4", "format: yardlog/3", 1);
    written.insert(ROOT.to_owned(), root);
    let task_s = written[&order]
        .lines()
        .position(|line| line.trim_start().starts_with("cycle: "));
    let (file, line, message) = refused(&written);
    assert_eq!((file, line), (order, task_s.map(|at| at + 1)), "{message}");
    assert!(message.contains("yardlog/3"), "{message}");
}

#[test]
fn the_versions_of_a_yard_log_of_the_third_format_record_no_cycle_and_its_next_write_records_one() {
    let mut log = started();
    let task =
        json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "open"}]);
    write(&mut log, &task, &context(&main_agent(), 5));
    let third: BTreeMap<String, String> = files(&log)
        .into_iter()
        .map(|(name, text)| {
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("cycle: "))
                .collect();
            let text = format!("{}\n", kept.join("\n")).replacen(
                "format: yardlog/4",
                "format: yardlog/3",
                1,
            );
            (name, text)
        })
        .collect();
    assert!(
        third[ROOT].starts_with("format: yardlog/3\n"),
        "{}",
        third[ROOT]
    );
    let mut read = YardLog::read(third[ROOT].as_bytes(), |name| {
        third.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap();
    assert_eq!(read.find(&handle("t1")).unwrap().versions[0].cycle, None);
    let again =
        json!([{"id": "t1", "kind": "task", "stage": "order", "title": "t1", "state": "active"}]);
    write(&mut read, &again, &context(&main_agent(), 6));
    let versions = &read.find(&handle("t1")).unwrap().versions;
    assert_eq!(versions[0].cycle, None, "the version written before it");
    assert_eq!(
        versions[1].cycle,
        Some(read.assembly().unwrap().current().unwrap().key),
        "the version written after it"
    );
}

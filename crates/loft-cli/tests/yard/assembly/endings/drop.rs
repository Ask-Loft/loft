//! Dropping an Assembly through `loft yard close --drop`: the close withdraws every open
//! submission and records the drop with the person's reason, the branch's head and the station
//! it was at, and the cycle ends as dropped. A dropped Assembly reads as dropped even once the
//! base branch holds it, refuses writes and answers as closed Yard Log does, and takes only the
//! closing of its pull request. A drop of a plain Yard Log, or with no reason, changes no file.

use serde_json::json;

use super::{approved_to_ship, dropped, merged_into_base, pr};
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, Yard, document};
use crate::yard::assembly::{ASK_AT_ORDER, STARTED, assembly, started};

#[test]
fn a_drop_withdraws_every_open_submission_and_keeps_the_reason_the_head_and_the_station() {
    let yard = started();
    let sent = yard.write("s1", ASK_AT_ORDER, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let (output, closed) = dropped(&yard, &["The shelf is no longer wanted."]);
    assert!(output.status.success(), "{closed}");
    assert_eq!(closed["outcome"], "dropped");
    assert_eq!(closed["dropped"]["station"], "order");
    assert_eq!(closed["dropped"]["head"], STARTED);
    let read = yard.read("s1", &[]);
    assert_eq!(read["submissions"], json!([]), "{read}");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "dropped");
    assert_eq!(assembly["station"], "order");
    assert_eq!(
        assembly["dropped"]["reason"],
        "The shelf is no longer wanted."
    );
    assert_eq!(assembly["dropped"]["head"], STARTED);
    let last = assembly["cycles"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["end"]["how"], "dropped", "{last}");
}

#[test]
fn a_drop_of_a_plain_yard_log_or_with_no_reason_is_refused_and_changes_nothing() {
    let plain = Yard::new();
    plain.write("s1", ASK, &[]);
    let before = snapshot(&plain.scratch.0);
    let (output, refused) = dropped(&plain, &["Not wanted."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "plain", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("only an Assembly"), "{message}");
    assert!(snapshot(&plain.scratch.0) == before, "a file changed");
    let yard = started();
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = dropped(&yard, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "reason", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_dropped_assembly_refuses_writes_and_answers_as_closed_yard_log_and_reads_as_dropped_once_merged()
 {
    let mut yard = started();
    yard.write("s1", ASK_AT_ORDER, &["--send"]);
    dropped(&yard, &["Not wanted."]);
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1"], ASK_AT_ORDER);
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
    let answers = r#"[{"block": "q1", "labels": ["Top"]}]"#;
    let output = yard.run_with(&["answer", "--session", "s1"], answers);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(document("answer", &output)["outcome"], "refused");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    merged_into_base(&mut yard);
    assert_eq!(assembly(&yard)["state"], "dropped");
}

#[test]
fn the_closing_of_its_pull_request_is_the_only_record_a_dropped_assembly_takes() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    dropped(&yard, &["The forge review found it unneeded."]);
    assert_eq!(assembly(&yard)["dropped"]["pullClosed"], false);
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "dropped", "{refused}");
    let (output, recorded) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{recorded}");
    assert_eq!(recorded["assembly"]["state"], "dropped");
    assert_eq!(assembly(&yard)["dropped"]["pullClosed"], true);
}

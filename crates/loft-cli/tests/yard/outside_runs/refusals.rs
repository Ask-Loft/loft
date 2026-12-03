//! The documents and the Yard Logs `loft yard usage` refuses, each leaving the run's session's
//! totals and event log as they were.

use serde_json::{Value, json};

use super::{counts, refused, request, reviewing, run_of};
use crate::common::Scratch;
use crate::common::stderr;
use crate::common::yard::{BRANCH, Yard};

fn one(task: &str) -> Value {
    run_of(task, &[request("e1", "m", &counts(1, 0, 0, 1))])
}

/// The run `r1` records, with `field` of the document removed.
fn without(field: &str) -> Value {
    let mut run = one("r1");
    run.as_object_mut().unwrap().remove(field);
    run
}

/// The run `r1` records, with its one request's `field` set to `value`.
fn with_request(field: &str, value: &Value) -> Value {
    let mut run = one("r1");
    run["requests"][0][field] = value.clone();
    run
}

#[test]
fn a_task_yard_log_does_not_hold_is_refused() {
    refused(
        &reviewing(),
        &one("nowhere"),
        "task",
        "holds no task `nowhere`",
    );
}

#[test]
fn a_task_assigned_to_another_session_or_to_none_is_refused() {
    let yard = reviewing();
    for task in ["r2", "r3"] {
        refused(
            &yard,
            &one(task),
            "task",
            "is not assigned to the session t1",
        );
    }
}

#[test]
fn a_document_without_requests_is_refused() {
    refused(
        &reviewing(),
        &run_of("r1", &[]),
        "input",
        "`requests` is missing or empty",
    );
}

#[test]
fn a_request_without_an_event_id_is_refused() {
    let mut run = one("r1");
    run["requests"][0]
        .as_object_mut()
        .unwrap()
        .remove("eventId");
    refused(&reviewing(), &run, "input", "`requests[0].eventId`");
}

#[test]
fn a_negative_count_is_refused() {
    let tokens = json!({ "input": -1, "cacheRead": 0, "cacheWrite": 0, "output": 1 });
    let run = with_request("tokens", &tokens);
    refused(
        &reviewing(),
        &run,
        "input",
        "`requests[0].tokens.input` is not a whole number",
    );
}

#[test]
fn a_count_that_is_not_a_whole_number_is_refused() {
    let run = with_request("tokens", &json!({ "input": 1.5, "output": 1 }));
    refused(
        &reviewing(),
        &run,
        "input",
        "`requests[0].tokens.input` is not a whole number",
    );
}

#[test]
fn a_document_without_its_host_session_or_task_or_a_request_without_its_model_is_refused() {
    let yard = reviewing();
    for field in ["host", "session", "task"] {
        refused(
            &yard,
            &without(field),
            "input",
            &format!("`{field}` is missing"),
        );
    }
    let mut run = one("r1");
    run["requests"][0].as_object_mut().unwrap().remove("model");
    refused(&yard, &run, "input", "`requests[0].model` is missing");
}

#[test]
fn a_time_that_is_no_utc_time_is_refused() {
    let yard = reviewing();
    let late = with_request("at", &json!("yesterday"));
    refused(&yard, &late, "input", "`requests[0].at` is no UTC time");
    for field in ["started", "ended"] {
        let mut run = one("r1");
        run[field] = json!("2026-01-01 10:00");
        refused(&yard, &run, "input", &format!("`{field}` is no UTC time"));
    }
}

#[test]
fn a_count_under_another_name_is_refused() {
    let run = with_request("tokens", &json!({ "input_tokens": 500, "output": 20 }));
    refused(
        &reviewing(),
        &run,
        "input",
        "`requests[0].tokens.input_tokens` is no count",
    );
}

#[test]
fn a_request_that_names_none_of_the_four_counts_is_refused() {
    let run = with_request("tokens", &json!({}));
    refused(
        &reviewing(),
        &run,
        "input",
        "`requests[0].tokens` names none of",
    );
}

#[test]
fn a_document_whose_requests_share_an_event_id_is_refused() {
    let run = run_of(
        "r1",
        &[
            request("e1", "m", &counts(1, 0, 0, 1)),
            request("e1", "m", &counts(2, 0, 0, 1)),
        ],
    );
    refused(&reviewing(), &run, "input", "event id `e1` is given twice");
}

#[test]
fn a_run_whose_session_has_an_active_stage_in_another_worktree_is_refused() {
    let yard = reviewing();
    let there = Scratch::empty();
    let stage = r#"[{"id": "there", "kind": "stage", "title": "There", "status": "active"}]"#;
    let tree = there.0.display().to_string();
    let opened = yard.write("t1", stage, &["--host", "codex", "--tree", &tree]);
    assert_eq!(opened["outcome"], "written", "{opened}");
    let canonical = there.0.canonicalize().unwrap().display().to_string();
    refused(&yard, &one("r1"), "tree", &canonical);
}

#[test]
fn a_branch_with_no_yard_log_is_refused_as_having_none() {
    refused(&Yard::new(), &one("r1"), "absent", "no Yard Log");
}

#[test]
fn a_yard_log_of_a_newer_format_is_refused_as_newer() {
    let yard = reviewing();
    yard.reformat(BRANCH, "yardlog/99");
    refused(&yard, &one("r1"), "newer", "newer");
}

#[test]
fn a_closed_yard_log_counts_no_request() {
    let yard = reviewing();
    let closed = yard.run(&["close", "--session", "s1"]);
    assert_eq!(closed.status.code(), Some(0), "{}", stderr(&closed));
    refused(&yard, &one("r1"), "closed", "Yard Log is closed");
}

#[test]
fn a_yard_log_that_a_merge_into_its_base_branch_closed_counts_no_request() {
    let mut yard = reviewing();
    let root = format!(".yard/{BRANCH}/yardlog.yaml");
    yard.git = yard.git.clone().holding("develop", &root, "2222222");
    refused(&yard, &one("r1"), "closed", "the merge closed it");
}

#[test]
fn a_request_without_a_time_or_with_a_null_time_is_refused() {
    let yard = reviewing();
    let mut run = one("r1");
    run["requests"][0].as_object_mut().unwrap().remove("at");
    refused(&yard, &run, "input", "`requests[0].at` is missing");
    refused(
        &yard,
        &with_request("at", &Value::Null),
        "input",
        "`requests[0].at` is missing",
    );
}

#[test]
fn a_field_the_document_does_not_define_is_refused() {
    let yard = reviewing();
    let mut run = one("r1");
    run["startedAt"] = json!("2026-01-01T10:00:00Z");
    refused(
        &yard,
        &run,
        "input",
        "`startedAt` is no field of the document",
    );
    let run = with_request("time", &json!("2026-01-01T10:00:00Z"));
    refused(
        &yard,
        &run,
        "input",
        "`requests[0].time` is no field of a request",
    );
}

#[test]
fn a_run_whose_end_comes_before_its_start_is_refused() {
    let mut run = one("r1");
    run["started"] = json!("2026-01-01T10:05:00Z");
    run["ended"] = json!("2026-01-01T10:00:00Z");
    refused(
        &reviewing(),
        &run,
        "input",
        "`ended` comes before `started`",
    );
}

#[test]
fn a_request_outside_the_runs_start_and_end_is_refused() {
    let yard = reviewing();
    let mut early = one("r1");
    early["started"] = json!("2026-01-01T10:00:06Z");
    refused(
        &yard,
        &early,
        "input",
        "`requests[0].at` comes before the run's start",
    );
    let mut late = one("r1");
    late["ended"] = json!("2026-01-01T10:00:04Z");
    refused(
        &yard,
        &late,
        "input",
        "`requests[0].at` comes after the run's end",
    );
}

#[test]
fn a_null_start_is_refused() {
    let mut run = one("r1");
    run["started"] = Value::Null;
    refused(&reviewing(), &run, "input", "`started` is no UTC time");
}

#[test]
fn a_time_whose_fraction_is_not_digits_is_refused() {
    let yard = reviewing();
    for at in ["2026-01-01T10:00:05.garbageZ", "2026-01-01T10:00:05.Z"] {
        refused(
            &yard,
            &with_request("at", &json!(at)),
            "input",
            "`requests[0].at` is no UTC time",
        );
    }
}

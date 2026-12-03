//! `loft yard usage`: the tokens of a run no Loft hook saw, recorded by the task assigned to its
//! session and counted toward that task's stage, through the page server that runs or, with none
//! running, as it would count them.

use std::process::Output;

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::stderr;
use crate::common::yard::events::{log, session_file};
use crate::common::yard::{EPOCH_TEXT, Yard, document};

/// A review stage of session `s1`'s main agent, with `r1` assigned to the Codex session `t1`,
/// `r2` to another session and `r3` to none.
const REVIEW: &str = r#"[
  {"id": "review", "kind": "stage", "title": "Review", "status": "active"},
  {"id": "r1", "kind": "task", "stage": "review", "title": "Codex review", "state": "active",
   "assignee": {"host": "codex", "session": "t1"}},
  {"id": "r2", "kind": "task", "stage": "review", "title": "Another review", "state": "active",
   "assignee": {"host": "codex", "session": "t2"}},
  {"id": "r3", "kind": "task", "stage": "review", "title": "Unassigned", "state": "open"}
]"#;

/// The key under which session `t1` of Codex keeps its files.
const T1: &str = "codex~t1";

fn reviewing() -> Yard {
    let yard = Yard::new();
    let written = yard.write("s1", REVIEW, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// A request of model `model` with event id `id` and the counts `tokens`.
fn request(id: &str, model: &str, tokens: &Value) -> Value {
    json!({ "eventId": id, "model": model, "at": "2026-01-01T10:00:05Z", "tokens": tokens })
}

fn counts(input: u64, read: u64, write: u64, output: u64) -> Value {
    json!({ "input": input, "cacheRead": read, "cacheWrite": write, "output": output })
}

/// The run `t1` of Codex, recorded by `task`, with `requests`.
fn run_of(task: &str, requests: &[Value]) -> Value {
    json!({ "host": "codex", "session": "t1", "task": task, "requests": requests })
}

fn usage(yard: &Yard, run: &Value) -> (Output, Value) {
    let output = yard.run_with(&["usage"], &run.to_string());
    let result = document("usage", &output);
    (output, result)
}

fn stage_key(yard: &Yard) -> String {
    let read = yard.read("s1", &[]);
    read["stages"][0]["key"].as_str().unwrap().to_owned()
}

fn totals(yard: &Yard) -> String {
    session_file(yard, "tokens", T1).expect("the run's totals file")
}

/// Asserts that `run` is refused and that nothing of the run's session was written.
fn refused(yard: &Yard, run: &Value, words: &str) {
    let (output, result) = usage(yard, run);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(result["outcome"], "refused");
    assert!(result["errors"].to_string().contains(words), "{result}");
    assert_eq!(session_file(yard, "tokens", T1), None);
    assert_eq!(log(yard, T1), Vec::<Value>::new());
}

#[test]
fn a_run_counts_toward_its_tasks_stage_as_its_sessions_main_agent_by_model() {
    let yard = reviewing();
    let run = run_of(
        "r1",
        &[
            request("e1", "gpt-astra", &counts(10, 20, 0, 3)),
            request("e2", "gpt-luna", &counts(1, 2, 0, 4)),
        ],
    );
    let (output, _) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = totals(&yard);
    let stage = stage_key(&yard);
    assert!(
        text.contains(&format!("  - stage: {stage}\n    input: 11\n")),
        "{text}"
    );
    assert!(
        text.contains("      - agent: main\n        input: 11\n"),
        "{text}"
    );
    assert!(text.contains("model: gpt-astra\n    input: 10\n"), "{text}");
    assert!(text.contains("model: gpt-luna\n    input: 1\n"), "{text}");
}

#[test]
fn a_request_that_names_no_time_ends_when_the_command_runs() {
    let yard = reviewing();
    let mut timeless = request("e1", "gpt-astra", &counts(1, 0, 0, 1));
    timeless.as_object_mut().unwrap().remove("at");
    let (output, _) = usage(&yard, &run_of("r1", &[timeless]));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(totals(&yard).contains(&format!("firstEnded: {EPOCH_TEXT}\n")));
}

#[test]
fn a_request_recorded_again_with_its_event_id_counts_once() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(10, 0, 0, 1))]);
    usage(&yard, &run);
    let (output, _) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        totals(&yard).contains("tokens:\n  input: 10\n"),
        "{}",
        totals(&yard)
    );
    assert_eq!(log(&yard, T1).len(), 1);
}

#[test]
fn a_request_that_leaves_out_a_count_makes_the_accounting_partial() {
    // Alone, the count left out is unreported and no zero stands in for it; beside a request
    // that reports it, the totals name it partial.
    let yard = reviewing();
    let without = json!({ "input": 10, "cacheRead": 5, "output": 1 });
    usage(
        &yard,
        &run_of("r1", &[request("e1", "gpt-astra", &without)]),
    );
    assert!(!totals(&yard).contains("cacheWrite"), "{}", totals(&yard));
    usage(
        &yard,
        &run_of("r1", &[request("e2", "gpt-astra", &counts(1, 0, 2, 1))]),
    );
    assert!(
        totals(&yard).contains("partial:\n    - cacheWrite\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn the_result_names_the_session_task_stage_and_number_recorded_and_leaves_the_revision() {
    let yard = reviewing();
    let before = yard.read("s1", &[])["revision"].clone();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(1, 0, 0, 1))]);
    let (_, result) = usage(&yard, &run);
    assert_eq!(result["outcome"], "recorded");
    assert_eq!(result["session"], "t1");
    assert_eq!(result["task"], "r1");
    assert_eq!(result["stage"], "review");
    assert_eq!(result["counted"], 1);
    assert_eq!(result["recorded"], "written");
    assert_eq!(result["revision"], before);
    assert_eq!(yard.read("s1", &[])["revision"], before);
}

#[test]
fn with_a_page_server_running_the_requests_are_posted_to_it() {
    let yard = reviewing();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(7, 0, 0, 1))]);
    let (output, result) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(result["recorded"], "posted");
    assert!(
        totals(&yard).contains("tokens:\n  input: 7\n"),
        "{}",
        totals(&yard)
    );
    drop(served);
}

#[test]
fn without_a_page_server_the_totals_are_those_the_page_server_would_count() {
    let run = run_of(
        "r1",
        &[
            request("e1", "gpt-astra", &counts(10, 20, 0, 3)),
            request("e2", "gpt-luna", &json!({ "input": 1, "output": 4 })),
        ],
    );
    let written = reviewing();
    usage(&written, &run);
    let posted = reviewing();
    let served = Served::start(
        &posted,
        &["--tree", &posted.scratch.0.display().to_string()],
    );
    usage(&posted, &run);
    drop(served);
    let stage = (stage_key(&written), stage_key(&posted));
    assert_eq!(
        totals(&written),
        totals(&posted).replace(&stage.1, &stage.0)
    );
}

#[test]
fn a_page_server_started_afterwards_counts_no_request_of_the_run_again() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(10, 0, 0, 1))]);
    usage(&yard, &run);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let (_, result) = usage(&yard, &run);
    assert_eq!(result["recorded"], "posted");
    let more = run_of("r1", &[request("e2", "gpt-astra", &counts(5, 0, 0, 1))]);
    usage(&yard, &more);
    drop(served);
    assert!(
        totals(&yard).contains("tokens:\n  input: 15\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_task_yard_log_does_not_hold_is_refused() {
    let yard = reviewing();
    let run = run_of("nowhere", &[request("e1", "m", &counts(1, 0, 0, 1))]);
    refused(&yard, &run, "holds no task `nowhere`");
}

#[test]
fn a_task_assigned_to_another_session_or_to_none_is_refused() {
    let yard = reviewing();
    for task in ["r2", "r3"] {
        let run = run_of(task, &[request("e1", "m", &counts(1, 0, 0, 1))]);
        refused(&yard, &run, "is not assigned to the session t1");
    }
}

#[test]
fn a_document_without_requests_is_refused() {
    let yard = reviewing();
    refused(&yard, &run_of("r1", &[]), "`requests` is missing or empty");
}

#[test]
fn a_request_without_an_event_id_is_refused() {
    let yard = reviewing();
    let mut anonymous = request("e1", "m", &counts(1, 0, 0, 1));
    anonymous.as_object_mut().unwrap().remove("eventId");
    refused(&yard, &run_of("r1", &[anonymous]), "`requests[0].eventId`");
}

#[test]
fn a_negative_count_is_refused() {
    let yard = reviewing();
    let tokens = json!({ "input": -1, "cacheRead": 0, "cacheWrite": 0, "output": 1 });
    let run = run_of("r1", &[request("e1", "m", &tokens)]);
    refused(
        &yard,
        &run,
        "`requests[0].tokens.input` is not a whole number",
    );
}

#[test]
fn a_closed_yard_log_counts_no_request() {
    let yard = reviewing();
    let closed = yard.run(&["close", "--session", "s1"]);
    assert_eq!(closed.status.code(), Some(0), "{}", stderr(&closed));
    let run = run_of("r1", &[request("e1", "m", &counts(1, 0, 0, 1))]);
    refused(&yard, &run, "Yard Log is closed");
}

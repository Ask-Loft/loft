//! How the requests are recorded: posted to the page server that runs, or, with none running,
//! as it records them under its lock.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::{counts, input, request, reviewing, run_of, stage_key, totals, usage, usage_under};
use crate::common::served::Served;
use crate::common::stderr;
use crate::common::yard::{Yard, document};

fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

/// The page server's lock, as a process that names no page server holds it.
fn lock_of(yard: &Yard) -> PathBuf {
    let home = yard.scratch.home().join(".yard");
    let _ = std::fs::remove_file(home.join("server.json"));
    home.join("server.lock")
}

#[test]
fn with_a_page_server_running_the_requests_are_posted_to_it() {
    let yard = reviewing();
    let server = served(&yard);
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(7, 0, 0, 1))]);
    let (output, result) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(result["recorded"], "posted");
    assert!(
        totals(&yard).contains("tokens:\n  input: 7\n"),
        "{}",
        totals(&yard)
    );
    drop(server);
}

#[test]
fn without_a_page_server_the_totals_are_those_the_page_server_would_count() {
    let run = run_of(
        "r1",
        &[
            request("e1", "gpt-astra", &counts(10, 20, 30, 3)),
            request("e2", "gpt-luna", &json!({ "input": 1, "output": 4 })),
        ],
    );
    let written = reviewing();
    usage(&written, &run);
    let posted = reviewing();
    let server = served(&posted);
    usage(&posted, &run);
    drop(server);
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
    let server = served(&yard);
    let (_, result) = usage(&yard, &run);
    assert_eq!(result["recorded"], "posted");
    assert_eq!(result["counted"], 0, "{result}");
    let more = run_of("r1", &[request("e2", "gpt-astra", &counts(5, 0, 0, 1))]);
    usage(&yard, &more);
    drop(server);
    assert!(
        totals(&yard).contains("tokens:\n  input: 15\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_second_recorder_records_once_the_one_holding_the_lock_frees_it() {
    let yard = reviewing();
    let held = yardlog_store::lock::lock(&lock_of(&yard)).unwrap();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let path = input(&yard, &run);
    let child = yard.spawn_with(&["usage", "--input", &path], &[]);
    thread::sleep(Duration::from_millis(300));
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(document("usage", &output)["recorded"], "written");
    assert!(
        totals(&yard).contains("tokens:\n  input: 3\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_recorder_that_cannot_take_the_lock_within_ten_seconds_says_it_is_held() {
    let yard = reviewing();
    let held = yardlog_store::lock::lock(&lock_of(&yard)).unwrap();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let (output, result) = usage_under(&yard, &run, &[("LOFT_CLOCK", "passing")]);
    drop(held);
    assert_eq!(output.status.code(), Some(1), "{result}");
    assert_eq!(result["errors"][0]["kind"], "page-server", "{result}");
    assert!(
        result["errors"].to_string().contains("lock is held"),
        "{result}"
    );
}

/// Records `e1` with one count, then `e1` again with another, which the page server rejects
/// as an event id used before with another payload; gives the second result.
fn rejected(yard: &Yard) -> Value {
    usage(
        yard,
        &run_of("r1", &[request("e1", "m", &counts(1, 0, 0, 1))]),
    );
    let both = [
        request("e1", "m", &counts(9, 0, 0, 1)),
        request("e2", "m", &counts(2, 0, 0, 1)),
    ];
    let (output, result) = usage(yard, &run_of("r1", &both));
    assert_eq!(output.status.code(), Some(1), "{result}");
    result
}

/// Asserts that `result` is the partial result of [`rejected`]: one request counted, and `e1`
/// named as not kept.
fn partial(result: &Value) {
    assert_eq!(result["outcome"], "partial", "{result}");
    assert_eq!(result["counted"], 1, "{result}");
    assert!(
        result["errors"].to_string().contains("`e1` was not kept"),
        "{result}"
    );
}

#[test]
fn a_request_kept_in_part_is_named_with_the_number_counted_without_a_page_server() {
    partial(&rejected(&reviewing()));
}

#[test]
fn a_request_the_page_server_rejects_is_named_with_the_number_counted() {
    let yard = reviewing();
    let server = served(&yard);
    let result = rejected(&yard);
    drop(server);
    partial(&result);
}

#[test]
fn a_recorder_waits_too_where_server_json_names_a_page_server_that_no_longer_runs() {
    let yard = reviewing();
    drop(served(&yard));
    let home = yard.scratch.home().join(".yard");
    assert!(
        home.join("server.json").is_file(),
        "a stopped server leaves its file"
    );
    let held = yardlog_store::lock::lock(&home.join("server.lock")).unwrap();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let path = input(&yard, &run);
    let child = yard.spawn_with(&["usage", "--input", &path], &[]);
    thread::sleep(Duration::from_millis(300));
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        totals(&yard).contains("tokens:\n  input: 3\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_recorder_waits_where_server_json_names_a_stopped_page_server_of_an_older_loft() {
    let yard = reviewing();
    drop(served(&yard));
    let file = yard.scratch.home().join(".yard/server.json");
    let mut named: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    named["version"] = json!("0.0.1");
    std::fs::write(&file, named.to_string()).unwrap();
    // Another recorder holds the lock, and `server.json` still names the stopped page server.
    let held = yardlog_store::lock::lock(&file.with_file_name("server.lock")).unwrap();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let path = input(&yard, &run);
    let child = yard.spawn_with(&["usage", "--input", &path], &[]);
    thread::sleep(Duration::from_millis(300));
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        totals(&yard).contains("tokens:\n  input: 3\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_page_server_of_an_older_loft_is_refused_before_anything_is_posted_to_it() {
    let yard = reviewing();
    let server = served(&yard);
    let file = yard.scratch.home().join(".yard/server.json");
    let mut named: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    named["version"] = json!("0.0.1");
    std::fs::write(&file, named.to_string()).unwrap();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    super::refused(&yard, &run, "page-server", "restart");
    drop(server);
}

#[test]
fn a_post_the_page_server_does_not_take_is_named_at_once_and_not_posted_again() {
    let yard = reviewing();
    let server = served(&yard);
    // A model name past the page server's limit on a body, which it does not take.
    let mut huge = request("e1", "m", &counts(3, 0, 0, 1));
    huge["model"] = json!("m".repeat(9 << 20));
    let (output, result) = usage(&yard, &run_of("r1", &[huge]));
    drop(server);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(result["errors"][0]["kind"], "page-server", "{result}");
    assert!(
        !result["errors"].to_string().contains("lock is held"),
        "{result}"
    );
}

#[test]
fn a_turn_the_page_server_rejects_leaves_the_run_recorded_and_says_so() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    usage(&yard, &run);
    // The same requests with a span of their own: the same turn ids, with other times.
    let mut spanned = run.clone();
    spanned["started"] = json!("2026-01-01T09:00:00Z");
    let (output, result) = usage(&yard, &spanned);
    assert_eq!(output.status.code(), Some(0), "{result}");
    assert_eq!(result["outcome"], "recorded");
    assert!(
        result["warnings"].to_string().contains("turn.start"),
        "{result}"
    );
}

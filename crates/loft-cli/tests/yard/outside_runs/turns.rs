//! The run as one turn of its session's main agent, which the page shows as when it worked.

use serde_json::{Value, json};

use super::{AT, T1, counts, request, reviewing, run_of, usage};
use crate::common::yard::events::session_file;

/// Two requests, at 10:00:05 and 10:00:09.
fn requests() -> [Value; 2] {
    let mut later = request("e2", "m", &counts(2, 0, 0, 1));
    later["at"] = json!("2026-01-01T10:00:09Z");
    [request("e1", "m", &counts(1, 0, 0, 1)), later]
}

fn turns(yard: &crate::common::yard::Yard) -> String {
    let text = session_file(yard, "activity", T1).expect("the run's activity file");
    text[text.find("turns:").expect("a turn")..].to_owned()
}

#[test]
fn a_run_that_names_its_start_and_end_shows_as_a_turn_from_the_one_to_the_other() {
    let yard = reviewing();
    let mut run = run_of("r1", &requests());
    run["started"] = json!("2026-01-01T09:58:00Z");
    run["ended"] = json!("2026-01-01T10:01:00Z");
    usage(&yard, &run);
    let expected = "turns:\n  - started: 2026-01-01T09:58:00Z\n    ended: 2026-01-01T10:01:00Z\n";
    assert!(turns(&yard).starts_with(expected), "{}", turns(&yard));
}

#[test]
fn a_run_that_names_no_start_or_end_turns_from_its_first_request_to_its_last() {
    let yard = reviewing();
    usage(&yard, &run_of("r1", &requests()));
    let expected = format!("turns:\n  - started: {AT}\n    ended: 2026-01-01T10:00:09Z\n");
    assert!(turns(&yard).starts_with(&expected), "{}", turns(&yard));
}

#[test]
fn recording_the_same_document_again_leaves_the_turn_as_it_was() {
    let yard = reviewing();
    let run = run_of("r1", &requests());
    usage(&yard, &run);
    let once = turns(&yard);
    let (output, result) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{result}");
    assert_eq!(turns(&yard), once);
}

#[test]
fn two_runs_of_one_task_in_the_same_second_are_two_turns() {
    let yard = reviewing();
    usage(
        &yard,
        &run_of("r1", &[request("e1", "m", &counts(1, 0, 0, 1))]),
    );
    usage(
        &yard,
        &run_of("r1", &[request("e2", "m", &counts(1, 0, 0, 1))]),
    );
    let span = format!("  - started: {AT}\n    ended: {AT}\n");
    assert_eq!(turns(&yard).matches(&span).count(), 2, "{}", turns(&yard));
}

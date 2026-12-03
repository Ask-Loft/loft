//! What a run's requests add to its session's totals, and what the result says of them.

use serde_json::json;

use super::{T1, counts, request, reviewing, run_of, stage_key, totals, usage};
use crate::common::stderr;
use crate::common::yard::EPOCH_TEXT;
use crate::common::yard::events::log;

#[test]
fn a_run_counts_toward_its_tasks_stage_as_its_sessions_main_agent_by_model() {
    let yard = reviewing();
    let run = run_of(
        "r1",
        &[
            request("e1", "gpt-astra", &counts(10, 20, 30, 3)),
            request("e2", "gpt-luna", &counts(1, 2, 3, 4)),
        ],
    );
    let (output, _) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = totals(&yard);
    let stage = stage_key(&yard);
    let sums = "input: 11\n    cacheRead: 22\n    cacheWrite: 33\n    output: 7\n";
    assert!(
        text.contains(&format!("  - stage: {stage}\n    {sums}")),
        "{text}"
    );
    let main =
        "        input: 11\n        cacheRead: 22\n        cacheWrite: 33\n        output: 7\n";
    assert!(
        text.contains(&format!("      - agent: main\n{main}")),
        "{text}"
    );
    let astra =
        "model: gpt-astra\n    input: 10\n    cacheRead: 20\n    cacheWrite: 30\n    output: 3\n";
    assert!(text.contains(astra), "{text}");
    let luna =
        "model: gpt-luna\n    input: 1\n    cacheRead: 2\n    cacheWrite: 3\n    output: 4\n";
    assert!(text.contains(luna), "{text}");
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
fn an_untimed_request_recorded_again_keeps_its_first_time_and_counts_once() {
    let yard = reviewing();
    let mut timeless = request("e1", "gpt-astra", &counts(10, 0, 0, 1));
    timeless.as_object_mut().unwrap().remove("at");
    let run = run_of("r1", &[timeless]);
    usage(&yard, &run);
    // A later run of the command: were the time taken anew, its digest would differ.
    let later = [("SOURCE_DATE_EPOCH", "1767229200")];
    let (output, result) = super::usage_under(&yard, &run, &later);
    assert_eq!(output.status.code(), Some(0), "{result}");
    assert_eq!(result["counted"], 0);
    assert!(
        totals(&yard).contains("tokens:\n  input: 10\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_request_recorded_again_with_its_event_id_counts_once() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(10, 0, 0, 1))]);
    usage(&yard, &run);
    let (output, result) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(result["counted"], 0, "{result}");
    assert!(
        totals(&yard).contains("tokens:\n  input: 10\n"),
        "{}",
        totals(&yard)
    );
    let requests = log(&yard, T1)
        .into_iter()
        .filter(|event| event["kind"] == "request");
    assert_eq!(requests.count(), 1);
}

#[test]
fn the_number_counted_leaves_out_requests_recorded_before() {
    let yard = reviewing();
    usage(
        &yard,
        &run_of("r1", &[request("e1", "m", &counts(1, 0, 0, 1))]),
    );
    let both = [
        request("e1", "m", &counts(1, 0, 0, 1)),
        request("e2", "m", &counts(2, 0, 0, 1)),
    ];
    let (_, result) = usage(&yard, &run_of("r1", &both));
    assert_eq!(result["counted"], 1, "{result}");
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
fn the_text_result_names_the_session_and_stage_as_plain_words() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(1, 0, 0, 1))]);
    let path = super::input(&yard, &run);
    let output = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .args(["yard", "usage", "--input", &path])
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(&output)
    );
    let line = "Recorded 1 request(s) of session t1 toward stage `review` (written)";
    assert!(said.contains(line), "{said}");
}

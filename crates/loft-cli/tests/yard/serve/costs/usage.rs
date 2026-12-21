//! What the page server makes of usage it cannot count, or counts apart: a counter it cannot read
//! is unreported, and the event that carried it is kept all the same; a request that reports no
//! tokens leaves the totals partial, and a compaction that reports none adds nothing. What a
//! session spent before a Yard Log kept its first event is counted apart, under `before`, and the
//! requests the mod dropped by their number, under `notCounted`.

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::events::{event, log, open, post, session_file, tokens};
use crate::common::yard::{ASK, Yard};

/// A page server for a tree whose branch holds no Yard Log yet.
fn unopened() -> (Yard, Served) {
    let yard = Yard::new();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// A request at second `second` of session `s1`'s agent `agent`, the main agent where it names
/// none, on `model`, with `input` input tokens and one of each other count.
fn request(yard: &Yard, second: u32, agent: Option<&str>, model: &str, input: u64) -> Value {
    let mut more = json!({ "model": model, "tokens": tokens(input, 1, 1, 1) });
    if let Some(id) = agent {
        more["agent"] = json!({ "id": id, "type": "Explore" });
    }
    event(yard, "request", second, &more)
}

/// What session `s1` spent before the Yard Log kept its first event: the main agent's 50 input
/// tokens on `opus` and subagent `a1`'s 20 on `haiku`.
const SPENT_BEFORE: &str = "before:
  - agent: main
    model: opus
    input: 50
    cacheRead: 1
    cacheWrite: 1
    output: 1
  - agent: a1
    type: Explore
    model: haiku
    input: 20
    cacheRead: 1
    cacheWrite: 1
    output: 1
";

#[test]
fn requests_made_before_a_yard_log_keeps_the_session_s_first_event_are_counted_apart() {
    let (yard, served) = unopened();
    let early = [
        request(&yard, 1, None, "opus", 50),
        request(&yard, 2, Some("a1"), "haiku", 20),
    ];
    assert_eq!(post(&served, &early)["skipped"], 2);
    yard.write("s1", ASK, &["--send"]);
    post(&served, &[request(&yard, 9, None, "opus", 7)]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("tokens:\n  input: 7\n"), "{text}");
    assert!(text.contains(SPENT_BEFORE), "{text}");
    assert_eq!(text.matches("input: 50").count(), 1, "{text}");
    let lines = log(&yard, "s1");
    assert_eq!(
        lines.iter().filter(|line| line["kind"] == "before").count(),
        1
    );
    post(&served, &[request(&yard, 10, None, "opus", 3)]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("tokens:\n  input: 10\n"), "{text}");
    assert!(text.contains(SPENT_BEFORE), "{text}");
}

#[test]
fn the_counts_before_are_rebuilt_from_the_event_log_after_the_page_server_is_replaced() {
    let (yard, served) = unopened();
    let early = [
        request(&yard, 1, None, "opus", 50),
        request(&yard, 2, Some("a1"), "haiku", 20),
    ];
    post(&served, &early);
    yard.write("s1", ASK, &["--send"]);
    post(&served, &[request(&yard, 9, None, "opus", 7)]);
    drop(served);
    let again = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    post(&again, &[request(&yard, 10, None, "opus", 3)]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("tokens:\n  input: 10\n"), "{text}");
    assert!(text.contains(SPENT_BEFORE), "{text}");
}

#[test]
fn a_request_posted_again_with_its_event_id_before_any_yard_log_keeps_its_session_counts_once() {
    let (yard, served) = unopened();
    let mut early = request(&yard, 1, None, "opus", 50);
    early["eventId"] = json!("e-1");
    post(&served, std::slice::from_ref(&early));
    post(&served, &[early]);
    yard.write("s1", ASK, &["--send"]);
    post(&served, &[request(&yard, 9, None, "opus", 7)]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(
        text.contains("before:\n  - agent: main\n    model: opus\n    input: 50\n"),
        "{text}"
    );
}

#[test]
fn requests_the_mod_dropped_are_counted_by_their_number_and_add_nothing_to_the_four_counts() {
    let (yard, served) = open();
    let mut after_drop = request(&yard, 5, None, "opus", 10);
    after_drop["dropped"] = json!(7);
    after_drop["droppedRequests"] = json!(3);
    post(&served, &[after_drop]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("notCounted: 3\n"), "{text}");
    assert!(
        text.contains(
            "tokens:\n  input: 10\n  cacheRead: 1\n  cacheWrite: 1\n  output: 1\nstages:"
        ),
        "{text}"
    );
}

#[test]
fn requests_dropped_before_the_session_s_first_kept_event_are_counted_in_the_yard_log_that_keeps_it()
 {
    let (yard, served) = unopened();
    let after_drop = event(
        &yard,
        "turn.start",
        1,
        &json!({ "dropped": 4, "droppedRequests": 2 }),
    );
    post(&served, &[after_drop]);
    yard.write("s1", ASK, &["--send"]);
    post(&served, &[request(&yard, 9, None, "opus", 7)]);
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("notCounted: 2\n"), "{text}");
    assert!(!text.contains("before:"), "{text}");
}

#[test]
fn a_request_with_an_unusable_counter_is_recorded_and_that_counter_is_unreported() {
    let (yard, served) = open();
    post(
        &served,
        &[
            event(
                &yard,
                "request",
                5,
                &json!({ "model": "opus", "tokens": { "input": 10, "cacheRead": 0, "cacheWrite": 0, "output": 2 } }),
            ),
            event(
                &yard,
                "request",
                6,
                &json!({ "model": "opus", "tokens": { "input": null, "cacheRead": 1.5, "cacheWrite": "3", "output": 4 } }),
            ),
        ],
    );
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(
        text.contains(
            "tokens:\n  input: 10\n  cacheRead: 0\n  cacheWrite: 0\n  output: 6\n  partial:\n    - input\n    - cacheRead\n    - cacheWrite\n"
        ),
        "{text}"
    );
    let events = yard.scratch.home().join(".yard/events/s1.jsonl");
    assert_eq!(std::fs::read_to_string(events).unwrap().lines().count(), 2);
}

#[test]
fn a_compaction_that_reports_no_tokens_adds_nothing_and_leaves_the_totals_complete() {
    let (yard, served) = open();
    post(
        &served,
        &[
            event(
                &yard,
                "request",
                5,
                &json!({ "model": "opus", "tokens": tokens(10, 1, 2, 3) }),
            ),
            event(
                &yard,
                "compaction",
                9,
                &json!({ "before": 900, "after": 100 }),
            ),
        ],
    );
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(text.contains("lastEnded: 2026-01-01T10:00:05Z\n"), "{text}");
    assert!(
        text.contains(
            "tokens:\n  input: 10\n  cacheRead: 1\n  cacheWrite: 2\n  output: 3\nstages:"
        ),
        "{text}"
    );
    assert!(!text.contains("partial"), "{text}");
    assert!(!text.contains("model: unknown"), "{text}");
}

#[test]
fn a_request_that_reports_no_tokens_makes_the_totals_partial() {
    let (yard, served) = open();
    post(
        &served,
        &[
            event(
                &yard,
                "request",
                5,
                &json!({ "model": "opus", "tokens": tokens(10, 1, 2, 3) }),
            ),
            event(&yard, "request", 9, &json!({ "model": "opus" })),
        ],
    );
    let text = session_file(&yard, "tokens", "s1").unwrap();
    assert!(
        text.contains(
            "tokens:\n  input: 10\n  cacheRead: 1\n  cacheWrite: 2\n  output: 3\n  partial:\n    - input\n    - cacheRead\n    - cacheWrite\n    - output\n"
        ),
        "{text}"
    );
}

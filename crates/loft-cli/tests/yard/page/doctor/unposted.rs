//! What the doctor reports of the events of a Claude Code session that are not recorded, by what
//! the page server keeps of them.
use serde_json::{Value, json};
use std::fs;

use super::{check, doctor, report};
use crate::common::served::free_port;
use crate::common::yard::Yard;

/// When the harness's clock stands.
const NOW: &str = "2026-01-01T00:00:00Z";

/// A home that keeps 57 events of session `s1`, 40 of them model requests, and that heard the
/// session at `heard`.
fn keeping(heard: &str) -> Yard {
    let yard = Yard::new();
    yard.heard(&[("s1", heard)]);
    let kept = json!({"s1": {
        "events": 57,
        "requests": 40,
        "since": "2025-12-31T23:00:00Z",
        "reason": "the page server answered 503",
        "at": NOW,
    }});
    let path = yard.scratch.home().join(".yard/unposted.json");
    fs::write(path, kept.to_string()).unwrap();
    yard
}

/// The doctor's row of the events of `session`, in a report that is a fault where `fault`.
fn row(yard: &Yard, session: Option<&str>, fault: bool) -> Value {
    let mut command = doctor(&yard.scratch, free_port());
    if let Some(session) = session {
        command.args(["--session", session]);
    }
    check(&report(command, fault), "claude-events").clone()
}

/// The words of `row`, each of `named` among them.
fn names(row: &Value, named: &[&str]) {
    let detail = row["detail"].as_str().unwrap();
    for word in named {
        assert!(detail.contains(word), "{word} in {detail}");
    }
}

#[test]
fn events_of_a_running_session_that_are_not_recorded_are_a_fault_with_their_numbers_since_and_why()
{
    let row = row(&keeping(NOW), Some("s1"), true);
    assert_eq!(row["state"], "unrecorded", "{row}");
    assert_eq!(row["fault"], true);
    let since = "2025-12-31T23:00:00Z";
    names(&row, &["57", "40", since, "the page server answered 503"]);
}

#[test]
fn events_lost_with_a_session_that_has_stopped_are_told_of_and_are_no_fault() {
    let row = row(&keeping("2025-12-31T23:58:00Z"), Some("s1"), false);
    assert_eq!(row["state"], "lost", "{row}");
    assert_eq!(row["fault"], false);
    let since = "2025-12-31T23:00:00Z";
    names(&row, &["57", "40", since, "the page server answered 503"]);
}

#[test]
fn a_session_nothing_is_kept_of_reads_so_with_where_a_mod_that_reaches_no_page_server_tells() {
    let row = row(&keeping(NOW), Some("s2"), false);
    assert_eq!(row["state"], "none-told", "{row}");
    assert_eq!(row["fault"], false);
    names(&row, &["reaches no page server", "in the session alone"]);
}

#[test]
fn without_session_the_report_says_which_session_s_events_it_checks() {
    let row = row(&keeping(NOW), None, false);
    assert_eq!(row["state"], "unchecked", "{row}");
    names(&row, &["--session"]);
}

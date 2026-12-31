//! What a beat tells of a session's events that are not recorded: kept in `~/.yard/unposted.json`
//! until a beat tells of none, and given with each Yard Log the session worked on, with whether
//! the session has stopped, so that counts which leave events out never read as complete.

use std::fs;

use serde_json::{Value, json};

use crate::common::served::{Served, log_of, served};
use crate::common::yard::events::{event, open, post};
use crate::common::yard::{ASK, BRANCH, Yard};
use crate::yard::serve::logs::stream_until;
use crate::yard::serve::trees::open_page;

/// What a beat tells of 57 events, 40 of them model requests.
fn told() -> Value {
    json!({
        "events": 57,
        "requests": 40,
        "since": "2025-12-31T23:00:00Z",
        "reason": "the page server answered 503",
    })
}

/// A beat of the Claude Code session `session`, which tells `unposted` of its events.
fn beat(served: &Served, session: &str, unposted: &Value) {
    let beat = json!({"session": session, "host": "claude-code", "unposted": unposted});
    assert_eq!(served.post_as_mod("/api/heard", &beat).status, 200);
}

/// A beat of `session` that tells of no event.
fn beat_of_none(served: &Served, session: &str) {
    let beat = json!({"session": session, "host": "claude-code"});
    assert_eq!(served.post_as_mod("/api/heard", &beat).status, 200);
}

/// The sessions `yard`'s Yard home keeps such events of.
fn kept(yard: &Yard) -> Vec<String> {
    let kept = yard.home_file("unposted.json");
    kept.as_object().unwrap().keys().cloned().collect()
}

/// What `yard`'s Yard Log gives of events that are not recorded.
fn given(yard: &Yard, served: &Served) -> Vec<Value> {
    let log = log_of(yard, served, BRANCH);
    log["unposted"].as_array().unwrap().clone()
}

#[test]
fn what_a_beat_tells_is_kept_and_outlasts_the_page_server_until_a_beat_tells_of_none() {
    let (yard, first) = open();
    beat(&first, "s1", &told());
    let kept_of = yard.home_file("unposted.json")["s1"].clone();
    for (name, value) in told().as_object().unwrap() {
        assert_eq!(&kept_of[name], value, "{kept_of}");
    }
    drop(first);
    let next = served(&yard);
    assert_eq!(given(&yard, &next).len(), 1);
    beat_of_none(&next, "s1");
    assert_eq!(kept(&yard), [] as [String; 0]);
    assert_eq!(given(&yard, &next), [] as [Value; 0]);
}

#[test]
fn a_beat_whose_account_does_not_read_is_heard_and_tells_of_none() {
    let (yard, served) = open();
    let field = |name: &str, value: Value| {
        let mut told = told();
        told[name] = value;
        told
    };
    for broken in [
        json!("many"),
        json!({}),
        field("events", json!(0)),
        field("events", json!("57")),
        field("requests", json!(-1)),
        field("since", json!("yesterday")),
        field("reason", json!(null)),
    ] {
        beat(&served, "s1", &told());
        yard.heard(&[]);
        beat(&served, "s1", &broken);
        assert_eq!(kept(&yard), [] as [String; 0], "{broken}");
        assert!(yard.home_file("sessions.json")["s1"].is_string());
    }
}

#[test]
fn a_beat_is_heard_where_what_it_tells_cannot_be_kept() {
    let (yard, served) = open();
    // No file can be read or written where a directory has its name.
    fs::create_dir_all(yard.scratch.home().join(".yard/unposted.json")).unwrap();
    for told in [told(), json!(null)] {
        yard.heard(&[]);
        beat(&served, "s1", &told);
        assert!(yard.home_file("sessions.json")["s1"].is_string(), "{told}");
    }
    let ended = json!({"session": "s1", "ended": true});
    assert_eq!(served.post_as_mod("/api/heard", &ended).status, 409);
}

#[test]
fn telling_of_none_for_a_session_that_has_ended_removes_what_is_kept_and_does_not_hear_it() {
    let (yard, served) = open();
    beat(&served, "s1", &told());
    let before = "2025-12-31T23:58:00Z";
    yard.heard(&[("s1", before)]);
    // Whatever it tells of events, none of them is of a session that goes on.
    for unposted in [told(), json!(null)] {
        let ended = json!({"session": "s1", "ended": true, "unposted": unposted});
        let answer = served.post_as_mod("/api/heard", &ended);
        assert_eq!(answer.status, 200);
        assert!(answer.json().get("heard").is_none());
        assert_eq!(kept(&yard), [] as [String; 0], "{unposted}");
        assert_eq!(yard.home_file("sessions.json"), json!({"s1": before}));
    }
}

#[test]
fn a_beat_that_does_not_say_plainly_whether_its_session_has_ended_is_refused() {
    let (yard, served) = open();
    beat(&served, "s1", &told());
    yard.heard(&[]);
    for ended in [json!("true"), json!(1), json!([]), json!(null)] {
        let beat = json!({"session": "s1", "ended": ended});
        let answer = served.post_as_mod("/api/heard", &beat);
        assert_eq!(answer.status, 400, "{ended}");
        assert_eq!(answer.json()["errors"][0]["kind"], "ended");
    }
    assert_eq!(kept(&yard), ["s1"]);
    assert_eq!(yard.home_file("sessions.json"), json!({}));
    let going_on = json!({"session": "s1", "ended": false});
    assert_eq!(served.post_as_mod("/api/heard", &going_on).status, 200);
    assert!(yard.home_file("sessions.json")["s1"].is_string());
}

#[test]
fn a_reason_is_kept_as_one_line_of_at_most_300_characters() {
    let (yard, served) = open();
    let mut long = told();
    long["reason"] = json!(format!("first line\nsecond {}", "é".repeat(400)));
    beat(&served, "s1", &long);
    let reason = yard.home_file("unposted.json")["s1"]["reason"].clone();
    let reason = reason.as_str().unwrap();
    assert_eq!(reason.chars().count(), 300, "{reason}");
    assert!(reason.starts_with("first line second é"), "{reason}");
}

#[test]
fn what_was_kept_of_a_session_more_than_90_days_ago_is_dropped_as_the_next_is_kept() {
    let (yard, served) = open();
    let of = |at: &str| {
        let mut kept = told();
        kept["at"] = json!(at);
        kept
    };
    let before = json!({
        "old": of("2025-10-02T23:59:59Z"),
        "recent": of("2025-10-03T00:00:00Z"),
    });
    let path = yard.scratch.home().join(".yard/unposted.json");
    fs::write(path, before.to_string()).unwrap();
    beat(&served, "s1", &told());
    assert_eq!(kept(&yard), ["recent", "s1"]);
}

#[test]
fn a_yard_log_gives_the_events_of_each_session_that_worked_on_it_and_whether_the_session_stopped() {
    let (yard, served) = open();
    post(&served, &[event(&yard, "turn.start", 0, &json!({}))]);
    beat(&served, "s1", &told());
    beat(&served, "stranger", &told());
    let of = |is_stopped: bool| {
        let mut given = told();
        given["host"] = json!("claude-code");
        given["session"] = json!("s1");
        given["stopped"] = json!(is_stopped);
        given
    };
    assert_eq!(given(&yard, &served), [of(false)]);
    yard.heard(&[("s1", "2025-12-31T23:58:00Z")]);
    assert_eq!(given(&yard, &served), [of(true)]);
}

#[test]
fn a_session_with_no_recorded_event_is_named_where_it_or_one_it_continues_owns_a_stage() {
    let (yard, served) = open();
    beat(&served, "s1", &told());
    assert_eq!(given(&yard, &served)[0]["session"], "s1");
    beat_of_none(&served, "s1");
    let continued = json!({"s2": "s1"});
    let path = yard.scratch.home().join(".yard/continuations.json");
    fs::write(path, continued.to_string()).unwrap();
    beat(&served, "s2", &told());
    assert_eq!(given(&yard, &served)[0]["session"], "s2");
}

#[test]
fn an_open_page_hears_as_events_are_told_of_and_as_they_are_recorded_after_all() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    // A session first heard while the page is open would be a change of its own.
    yard.heard(&[("s1", "2026-01-01T00:00:00Z")]);
    let served = served(&yard);
    let mut page = open_page(&served);
    beat(&served, "s1", &told());
    assert!(stream_until(&mut page, "change"), "as they are told of");
    beat_of_none(&served, "s1");
    assert!(stream_until(&mut page, "change"), "as they are recorded");
}

//! Observations whose events the page server would reject however often they were sent: the relay
//! names those, by their places in the batch, and leaves every other to be sent again.

use std::fs;

use serde_json::{Value, json};

use super::delivery::{request_in, sites};
use super::{observed, posted, relay, specified, turn};
use crate::common::stderr;
use crate::common::yard::Yard;
use crate::common::yard::events::{event, log, post};

/// Makes the events kept for the observation `id` of session `s1`, which a batch sent again comes to,
/// ones the page server cannot read, as an earlier `loft` or a damaged file may have left them.
fn unreadable(yard: &Yard, id: &str) {
    let path = yard.scratch.home().join(".yard/claude/observed/s1.json");
    let mut kept: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let translated = kept["translated"].as_array_mut().unwrap();
    let found = translated.iter_mut().find(|kept| kept["id"] == id);
    let events = found.unwrap()["events"].as_array_mut().unwrap();
    events[0]["at"] = json!("SECRET");
    events.push(events[0].clone());
    fs::write(&path, kept.to_string()).unwrap();
}

/// The place of each observation the relay of `batch` names as never to be taken, each once.
fn named(yard: &Yard, batch: &[Value]) -> Vec<Value> {
    let output = relay(yard, batch);
    assert!(!stderr(&output).contains("SECRET"), "{}", stderr(&output));
    sites(&output)
        .iter()
        .map(|site| site["path"].clone())
        .collect()
}

#[test]
fn an_observation_whose_event_the_page_server_cannot_read_is_named_and_the_rest_is_taken() {
    let (yard, _served) = specified();
    let mut batch = turn(&yard);
    assert!(relay(&yard, &batch[..2]).status.success());
    unreadable(&yard, "o2");
    // The first observation comes to no event, so that no place is an event's own.
    let plain = crate::common::Scratch::empty();
    let outside = json!({"session": "s9", "dir": plain.0.canonicalize().unwrap()});
    batch.insert(0, observed(&yard, "o0", "turn.start", &outside));
    for attempt in ["first", "retry"] {
        assert_eq!(named(&yard, &batch), ["/observations/2"], "{attempt}");
        assert_eq!(posted(&yard).len(), 8, "{attempt}: each other is kept once");
    }
    batch.remove(2);
    let output = relay(&yard, &batch);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(posted(&yard).len(), 8);
}

#[test]
fn only_what_is_never_taken_is_named_beside_what_may_be_taken_later_and_what_was() {
    let (yard, served) = specified();
    let turn = turn(&yard);
    assert!(relay(&yard, &turn[..1]).status.success());
    unreadable(&yard, "o1");
    let earlier = json!({"eventId": "o8", "turn": "t0", "host": "claude-code"});
    let earlier = event(&yard, "turn.start", 1, &earlier);
    assert_eq!(post(&served, &[earlier])["recorded"], 1);
    // The page server can write no log of session `s8` for now.
    let blocked = yard.scratch.home().join(".yard/events/s8.jsonl");
    fs::create_dir_all(&blocked).unwrap();
    let later = request_in(&yard, "r1", &yard.scratch.0);
    let [unread, good, collides] = [0, 1, 7].map(|at| turn[at].clone());
    let batch = [later.clone(), unread, good.clone(), collides];
    assert_eq!(named(&yard, &batch), ["/observations/1", "/observations/3"]);
    let ids = |session: &str| -> Vec<Value> {
        let events = log(&yard, session);
        events
            .iter()
            .map(|event| event["eventId"].clone())
            .collect()
    };
    assert_eq!(ids("s1"), ["o1", "o8", "o2"], "the good one is kept");
    // What is left names nothing, and is taken with what came since once it can be.
    let rest = [later, good, turn[2].clone()];
    assert_eq!(named(&yard, &rest), Vec::<Value>::new());
    assert_eq!(ids("s1"), ["o1", "o8", "o2", "o3"], "later ones go on");
    fs::remove_dir(&blocked).unwrap();
    assert!(relay(&yard, &rest).status.success());
    assert_eq!(ids("s8"), ["r1"]);
    assert_eq!(ids("s1"), ["o1", "o8", "o2", "o3"], "none is kept twice");
}

#[test]
fn a_denial_requires_a_failed_tool_end() {
    let (yard, _served) = specified();
    let mut batch = turn(&yard);
    batch[3]["denied"] = json!(true);
    for failed in [Value::Null, json!(false)] {
        batch[3]["failed"] = failed;
        assert_eq!(relay(&yard, &batch).status.code(), Some(1));
        assert_eq!(posted(&yard), Vec::<Value>::new());
    }
}

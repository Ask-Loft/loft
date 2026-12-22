//! What an observation says beside the event it comes to: the host's version and the provider of a
//! model request, and how many observations, and requests among them, the mod dropped before it. The
//! page server counts each as it does where the mod posts events of its own.

use std::fs;

use serde_json::{Value, json};

use super::{log, observed, open, posted, relay};
use crate::common::stderr;
use crate::common::yard::Yard;
use crate::common::yard::events::{keys, merged, post, session_file, tokens};
use crate::yard::agents::on_request::{asks, on_request};

fn relays(yard: &Yard, batch: &[Value]) {
    let output = relay(yard, batch);
    assert!(output.status.success(), "{}", stderr(&output));
}

/// A request `id` that reports the host's version and provider, with `more`.
fn request(yard: &Yard, id: &str, more: &Value) -> Value {
    let reported = json!({"model": "opus", "tokens": tokens(10, 1, 1, 1),
        "hostVersion": "2.1.334", "provider": "bedrock"});
    observed(yard, id, "request", &merged(reported, more))
}

#[test]
fn a_request_s_version_and_provider_and_the_requests_dropped_reach_the_counts_kept() {
    let (yard, _served) = open();
    let dropping = json!({"dropped": 7, "droppedRequests": 3});
    let batch = [request(&yard, "o1", &dropping)];
    // The reply was lost: the same batch comes to the same event, which is counted once.
    for _ in 0..2 {
        relays(&yard, &batch);
        let events = posted(&yard);
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0]["hostVersion"], "2.1.334");
        assert_eq!(events[0]["provider"], "bedrock");
        assert_eq!(events[0]["dropped"], 7);
        assert_eq!(events[0]["droppedRequests"], 3);
        let text = session_file(&yard, "tokens", "s1").unwrap();
        for said in [
            "hostVersion: 2.1.334\n",
            "    provider: bedrock\n",
            "notCounted: 3\n",
            "tokens:\n  input: 10\n",
        ] {
            assert!(text.contains(said), "{said} in {text}");
        }
    }
}

#[test]
fn a_batch_counts_as_the_mod_s_own_events_of_it_do() {
    let (relayed, _one) = open();
    let (told, served) = open();
    let of = |yard: &Yard| {
        [
            request(yard, "o1", &json!({"dropped": 2, "droppedRequests": 1})),
            request(yard, "o2", &json!({"provider": "vertex"})),
        ]
    };
    relays(&relayed, &of(&relayed));
    let events = of(&told).map(|mut event| {
        let id = event.as_object_mut().unwrap().remove("id").unwrap();
        event["eventId"] = id;
        event["host"] = json!("claude-code");
        event
    });
    post(&served, &events);
    let counts = |yard: &Yard| {
        let (stage, submission) = keys(yard);
        let text = session_file(yard, "tokens", "s1").unwrap();
        text.replace(&stage, "STAGE").replace(&submission, "SENT")
    };
    assert_eq!(counts(&relayed), counts(&told));
}

#[test]
fn what_was_dropped_before_an_observation_that_came_to_no_event_is_said_once_by_the_next_event() {
    let (yard, _served) = open();
    let kept = yard.scratch.home().join(".yard/claude/observed");
    fs::create_dir_all(&kept).unwrap();
    let held = json!({"dropped": 2, "dropped_requests": 2});
    fs::write(kept.join("s1.json"), held.to_string()).unwrap();
    let dropping = json!({"dropped": 4, "droppedRequests": 1});
    let batch = [
        request(&yard, "o1", &dropping),
        request(&yard, "o2", &json!({})),
    ];
    relays(&yard, &batch);
    let events = posted(&yard);
    assert_eq!(events[0]["dropped"], 6, "{events:?}");
    assert_eq!(events[0]["droppedRequests"], 3, "{events:?}");
    assert_eq!(events[1].get("dropped"), None, "{events:?}");
    assert_eq!(events[1].get("droppedRequests"), None, "{events:?}");
}

#[test]
fn an_observation_of_a_session_in_which_yard_client_waits_comes_to_nothing_until_it_asks() {
    let (yard, _served) = open();
    let yard = on_request(yard);
    let at = |id| request(&yard, id, &json!({"session": "s9"}));
    relays(&yard, &[at("o1")]);
    assert_eq!(log(&yard, "s9"), Vec::<Value>::new());
    asks(&yard, "s9");
    relays(&yard, &[at("o2")]);
    let events = log(&yard, "s9");
    let ids: Vec<_> = events
        .iter()
        .map(|event| event["eventId"].clone())
        .collect();
    assert!(ids.contains(&json!("o2")), "{events:?}");
    assert!(!ids.contains(&json!("o1")), "{events:?}");
}

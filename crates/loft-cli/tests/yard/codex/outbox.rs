//! The Codex adapter's queue, delivered to the actual local page server: a request queued by an
//! adapter that did not classify cache writes is classified by the adapter's rule as it is
//! posted, and one the page server already holds is not counted twice. A session's end that names
//! a subagent queues that subagent's end alone.

use std::fs;

use serde_json::{Value, json};

use crate::common::eventually;
use crate::common::served::Served;
use crate::common::yard::events::{event, post};
use crate::common::yard::{ASK, BRANCH, Yard};
use crate::yard::codex::{event as native, hook, queue, state, watch};

/// A request queued by an adapter that did not classify cache writes: a subscription account's
/// zero count in its tokens.
fn unclassified(yard: &Yard) -> Value {
    event(
        yard,
        "request",
        1,
        &json!({
            "host": "codex",
            "eventId": "queued",
            "model": "fixture",
            "tokens": {"input": 70, "cacheRead": 30, "cacheWrite": 0, "output": 5},
            "usageSource": {"account": "chatgpt"},
        }),
    )
}

/// Yard Log with session `s1`'s stage active, a page server, and the Codex session's state.
fn start() -> (Yard, Served) {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--host", "codex", "--send"]);
    let served = Served::start(&yard, &["--tree", yard.scratch.0.to_str().unwrap()]);
    hook(&yard, &super::event(&yard, "UserPromptSubmit"));
    (yard, served)
}

/// Delivers the adapter's queue to `served` and waits until the queue is empty.
fn deliver(yard: &Yard, served: &Served) {
    let input = super::event(yard, "UserPromptSubmit");
    let _worker = watch(
        yard,
        &input,
        &yard.clock,
        &["--port", &served.port.to_string()],
    );
    let emptied = eventually(|| {
        let kept = state(yard);
        kept["events"] == json!([]) && kept["in_flight"] == json!([])
    });
    assert!(emptied, "{}", state(yard));
}

/// Session `s1`'s requests, as the page server keeps them.
fn requests(yard: &Yard) -> Vec<Value> {
    let path = yard.scratch.home().join(".yard/events/codex~s1.jsonl");
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["kind"] == "request")
        .collect()
}

/// The tokens of every session, as the page server sums them.
fn summed(yard: &Yard, served: &Served) -> Value {
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let reply = served.get(&format!("/api/log?tree={tree}&branch={BRANCH}"));
    reply.json()["tokenSums"]["all"].clone()
}

#[test]
fn a_request_queued_before_the_upgrade_reaches_the_page_server_classified() {
    let (yard, served) = start();
    queue(&yard, "events", &unclassified(&yard));
    deliver(&yard, &served);
    let kept = requests(&yard);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0]["tokens"].get("cacheWrite").is_none(), "{}", kept[0]);
    assert_eq!(
        kept[0]["usageSource"],
        json!({"account":"chatgpt","reported":{"cacheWrite":0}})
    );
    let sums = summed(&yard, &served);
    assert!(sums.get("cacheWrite").is_none(), "{sums}");
    assert_eq!(sums["input"], 70);
}

#[test]
fn a_queued_request_the_page_server_already_holds_leaves_the_queue_and_is_counted_once() {
    let (yard, served) = start();
    let held = unclassified(&yard);
    assert_eq!(post(&served, std::slice::from_ref(&held))["recorded"], 1);
    queue(&yard, "in_flight", &held);
    deliver(&yard, &served);
    let kept = requests(&yard);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0]["eventId"], "queued");
    assert_eq!(summed(&yard, &served)["input"], 70);
}

#[test]
fn a_session_end_that_names_a_subagent_ends_that_subagent_s_activity_alone() {
    let yard = Yard::opted_in();
    hook(&yard, &native(&yard, "UserPromptSubmit"));
    let of = |name: &str, id: &str| {
        let mut input = native(&yard, name);
        input["agent_id"] = json!(id);
        input["agent_type"] = json!("explorer");
        input
    };
    hook(&yard, &of("SubagentStart", "first"));
    hook(&yard, &of("SubagentStart", "sibling"));
    let before = state(&yard)["events"].as_array().unwrap().len();
    hook(&yard, &of("SessionEnd", "first"));
    let mut tool = of("PreToolUse", "sibling");
    tool.as_object_mut().unwrap().remove("agent_type");
    tool["tool_name"] = json!("Bash");
    tool["tool_use_id"] = json!("call-one");
    hook(&yard, &tool);
    hook(&yard, &of("SubagentStop", "sibling"));
    hook(&yard, &native(&yard, "Stop"));
    let kept = state(&yard);
    let after: Vec<(&str, &Value)> = kept["events"].as_array().unwrap()[before..]
        .iter()
        .filter(|event| event["kind"] != "request")
        .map(|event| (event["kind"].as_str().unwrap(), &event["agent"]["id"]))
        .collect();
    assert_eq!(
        after,
        [
            ("subagent.end", &json!("first")),
            ("tool.start", &json!("sibling")),
            ("subagent.end", &json!("sibling")),
            ("turn.end", &Value::Null),
        ]
    );
    assert_eq!(kept["stopped"], false);
}

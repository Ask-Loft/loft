//! The guards in the Codex Yard hook read the session's events that the adapter still holds,
//! being posted or waiting, after those its page server keeps, so that a guard does not judge a
//! tool call by a mode the worker has not yet told the page server.

use std::fs;

use serde_json::{Value, json};

use crate::served::Served;
use crate::yard::Yard;
use crate::yard_claude_guards::PRODUCT;
use crate::yard_codex::{event, hook, state};
use crate::yard_serve_events::{dir, post};

/// A repository holding the Reading List's `spec/` with a change under it that git sees, Yard
/// Log open on an active stage and its page server serving it.
fn served() -> (Yard, Served) {
    let mut yard = Yard::with_spec();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let stage = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;
    yard.write("s1", stage, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// A `PreToolUse` of the Codex session's main agent, call `call`, that patches `path`.
fn patching(yard: &Yard, call: &str, file: &str) -> Value {
    let patch = format!("*** Begin Patch\n*** Update File: {file}\n@@\n-a\n+b\n*** End Patch\n");
    let mut start = event(yard, "PreToolUse");
    start["tool_name"] = json!("apply_patch");
    start["tool_use_id"] = json!(call);
    start["tool_input"] = json!(patch);
    start
}

/// The reason the hook's document denies its tool call with, where it denies it.
fn denied(document: &Value) -> Option<&str> {
    let specific = &document["hookOutput"]["hookSpecificOutput"];
    (specific["permissionDecision"] == "deny")
        .then(|| specific["permissionDecisionReason"].as_str())?
}

/// An event of the Codex session's main agent, as the adapter queues it.
fn of_main(yard: &Yard, kind: &str, more: &Value) -> Value {
    let mut event = json!({"host": "codex", "session": "codex-session", "dir": dir(yard),
        "at": "2026-01-01T00:00:01Z", "kind": kind});
    for (name, value) in more.as_object().unwrap() {
        event[name] = value.clone();
    }
    event
}

/// The patch under `spec/` that moves the Codex session's main agent to `spec`.
fn spec_patch(yard: &Yard) -> Value {
    of_main(
        yard,
        "tool.start",
        &json!({"tool": "apply_patch", "call": "c0", "edits": ["spec"]}),
    )
}

/// Makes the Codex session's state hold `in_flight` as the events being posted.
fn holding_in_flight(yard: &Yard, in_flight: &[Value]) {
    let file = yard
        .scratch
        .home()
        .join(".yard/codex/codex-session/state.json");
    let mut held = state(yard);
    held["in_flight"] = json!(in_flight);
    fs::write(file, serde_json::to_vec(&held).unwrap()).unwrap();
}

#[test]
fn a_codex_patch_of_code_right_after_a_waiting_patch_of_spec_is_denied() {
    let (yard, _served) = served();
    let spec = hook(&yard, &patching(&yard, "c-1", PRODUCT));
    assert!(denied(&spec).is_none(), "{spec}");
    let waiting = state(&yard)["events"].as_array().unwrap().clone();
    assert!(
        waiting
            .iter()
            .any(|event| event["kind"] == "tool.start" && event["call"] == "c-1"),
        "{waiting:?}"
    );
    let code = hook(&yard, &patching(&yard, "c-2", "src/lib.rs"));
    assert!(
        denied(&code).is_some_and(|reason| reason.contains("code-in-spec")),
        "{code}"
    );
}

#[test]
fn a_held_answer_that_spec_is_clean_lets_the_next_codex_patch_of_code_through() {
    let (yard, served) = served();
    post(&served, &[spec_patch(&yard)]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    holding_in_flight(
        &yard,
        &[of_main(&yard, "spec.state", &json!({"changed": false}))],
    );
    let code = hook(&yard, &patching(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_held_event_the_page_server_already_keeps_moves_the_agent_once() {
    let (yard, served) = served();
    let clean = of_main(&yard, "spec.state", &json!({"changed": false}));
    post(&served, &[spec_patch(&yard), clean.clone()]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    holding_in_flight(&yard, &[spec_patch(&yard), clean]);
    let code = hook(&yard, &patching(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

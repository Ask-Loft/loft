//! The guards in the Codex Yard hook read the session's events that the adapter still holds,
//! being posted or waiting, after those its page server keeps, so that a guard does not judge a
//! tool call by a mode the worker has not yet told the page server.

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::Yard;
use crate::common::yard::claude::{PRODUCT, denied};
use crate::common::yard::events::{dir, post};
use crate::yard::codex::guards::{patching, spec_patch};
use crate::yard::codex::{event, hook, queue, state};

/// The Reading List's tree with Yard Log open on an active stage, its page server serving it,
/// and a change under `spec/` that git sees.
fn served() -> (Yard, Served) {
    let (mut yard, served) = crate::common::yard::claude::served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    (yard, served)
}

/// A `PreToolUse` of the Codex session's main agent, call `call`, that patches `file`.
fn patching_as(yard: &Yard, call: &str, file: &str) -> Value {
    let mut start = patching(yard, &[file]);
    start["tool_use_id"] = json!(call);
    start
}

/// The Codex session's main agent's answer that `spec/` holds no change.
fn clean(yard: &Yard) -> Value {
    json!({"host": "codex", "session": "codex-session", "dir": dir(yard),
        "at": "2026-01-01T00:00:01Z", "kind": "spec.state", "changed": false})
}

/// Makes the Codex session's state hold `events` as the batch being posted.
fn holding_in_flight(yard: &Yard, events: &[Value]) {
    hook(yard, &event(yard, "UserPromptSubmit"));
    for held in events {
        queue(yard, "in_flight", held);
    }
}

#[test]
fn a_codex_patch_of_code_right_after_a_waiting_patch_of_spec_is_denied() {
    let (yard, _served) = served();
    let spec = hook(&yard, &patching_as(&yard, "c-1", PRODUCT));
    assert!(denied(&spec).is_none(), "{spec}");
    let waiting = state(&yard)["events"].as_array().unwrap().clone();
    assert!(
        waiting
            .iter()
            .any(|event| event["kind"] == "tool.start" && event["call"] == "c-1"),
        "{waiting:?}"
    );
    let code = hook(&yard, &patching_as(&yard, "c-2", "src/lib.rs"));
    assert!(
        denied(&code).is_some_and(|reason| reason.contains("code-in-spec")),
        "{code}"
    );
}

#[test]
fn a_held_answer_that_spec_is_clean_lets_the_next_codex_patch_of_code_through() {
    let (yard, served) = served();
    post(&served, &[spec_patch(&yard)]);
    holding_in_flight(&yard, &[clean(&yard)]);
    let code = hook(&yard, &patching_as(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_held_event_the_page_server_already_keeps_moves_the_agent_once() {
    let (yard, served) = served();
    post(&served, &[spec_patch(&yard), clean(&yard)]);
    holding_in_flight(&yard, &[spec_patch(&yard), clean(&yard)]);
    let code = hook(&yard, &patching_as(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_held_patch_the_page_server_kept_before_a_stage_was_made_active_does_not_undo_it() {
    let (yard, served) = served();
    let active = json!({"host": "codex", "session": "codex-session", "dir": dir(&yard),
        "at": "2026-01-01T00:00:02Z", "kind": "stage.active"});
    post(&served, &[spec_patch(&yard), active]);
    holding_in_flight(&yard, &[spec_patch(&yard)]);
    let code = hook(&yard, &patching_as(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_codex_write_right_after_a_waiting_patch_of_spec_is_judged_in_spec() {
    let (yard, _served) = served();
    hook(&yard, &patching_as(&yard, "c-1", PRODUCT));
    let active = r#"[{"id": "next", "kind": "stage", "title": "Next", "status": "active"}]"#;
    let written = yard.write("codex-session", active, &["--host", "codex"]);
    assert_eq!(written["outcome"], "refused", "{written}");
    assert!(
        written["errors"][0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("stage-or-plan-in-spec")),
        "{written}"
    );
}

#[test]
fn a_waiting_event_is_heard_in_time_among_those_that_reached_the_log_another_way() {
    let (yard, served) = served();
    let at = |second: u32| format!("2026-01-01T00:00:0{second}Z");
    let of_main = |kind: &str, second: u32| {
        json!({"host": "codex", "session": "codex-session", "dir": dir(&yard),
            "at": at(second), "kind": kind})
    };
    post(&served, &[of_main("plan.start", 0)]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let mut edit = spec_patch(&yard);
    edit["at"] = json!(at(1));
    queue(&yard, "events", &edit);
    let mut approved = of_main("plan.approved", 2);
    approved["by"] = json!("person");
    post(&served, &[approved]);
    let code = hook(&yard, &patching_as(&yard, "c-2", "src/lib.rs"));
    assert!(denied(&code).is_none(), "{code}");
}

//! Each agent's stretches of plan mode and spec mode, as the page server keeps them in the
//! session's activity file from the events it hears (the Feature "Keep each agent's mode").

use serde_json::json;

use crate::common::yard::events::{event, open, post, session_file};

#[test]
fn a_subagent_s_spec_edits_are_kept_as_its_own_stretch_and_its_permission_mode_is_not() {
    let (yard, served) = open();
    let sub = json!({ "id": "a1", "type": "Plan" });
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(
                &yard,
                "tool.start",
                1,
                &json!({ "agent": sub, "tool": "Edit", "call": "e1", "spec": true }),
            ),
            event(&yard, "plan.start", 2, &json!({ "agent": sub })),
            event(&yard, "subagent.end", 3, &json!({ "agent": sub })),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(
        text.contains(
            "spec:\n  - started: 2026-01-01T10:00:01Z\n    ended: 2026-01-01T10:00:03Z\n    agent: a1\n    type: Plan\n"
        ),
        "{text}"
    );
    assert!(!text.contains("plan:"), "{text}");
}

#[test]
fn spec_mode_ends_when_spec_holds_no_change_and_not_at_another_edit_or_the_end_of_a_turn() {
    let (yard, served) = open();
    let edit = |call: &str, spec: bool| json!({ "tool": "Edit", "call": call, "spec": spec });
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(&yard, "tool.start", 1, &edit("e1", true)),
            event(&yard, "tool.start", 2, &edit("e2", false)),
            event(&yard, "turn.end", 3, &json!({})),
            event(&yard, "turn.start", 4, &json!({})),
            event(&yard, "spec.state", 5, &json!({ "changed": true })),
            event(&yard, "spec.state", 6, &json!({ "changed": false })),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(
        text.contains(
            "spec:\n  - started: 2026-01-01T10:00:01Z\n    ended: 2026-01-01T10:00:06Z\n"
        ),
        "{text}"
    );
}

#[test]
fn a_codex_patch_that_edits_spec_starts_spec_mode() {
    let (yard, served) = open();
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(
                &yard,
                "tool.start",
                1,
                &json!({ "tool": "apply_patch", "call": "p1", "edits": ["spec", "code"] }),
            ),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(
        text.contains("spec:\n  - started: 2026-01-01T10:00:01Z\n"),
        "{text}"
    );
}

#[test]
fn an_edit_outside_spec_starts_no_stretch() {
    let (yard, served) = open();
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(
                &yard,
                "tool.start",
                1,
                &json!({ "tool": "Edit", "call": "e1", "spec": false }),
            ),
            event(
                &yard,
                "tool.start",
                2,
                &json!({ "tool": "apply_patch", "call": "p1", "edits": ["code", "other"] }),
            ),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(!text.contains("spec:"), "{text}");
}

#[test]
fn plan_and_spec_mode_go_on_across_the_end_of_a_turn() {
    let (yard, served) = open();
    let sub = json!({ "id": "a1", "type": "Explore" });
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(&yard, "plan.start", 1, &json!({})),
            event(
                &yard,
                "tool.start",
                2,
                &json!({ "agent": sub, "tool": "Edit", "call": "e1", "spec": true }),
            ),
            event(&yard, "turn.end", 3, &json!({})),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(
        text.contains("plan:\n  - started: 2026-01-01T10:00:01Z\nspec:\n  - started: 2026-01-01T10:00:02Z\n    agent: a1\n"),
        "{text}"
    );
}

#[test]
fn a_plan_sent_starts_plan_mode_and_a_stage_made_active_ends_it() {
    let (yard, served) = open();
    let written = json!({ "via": "write" });
    post(
        &served,
        &[
            event(&yard, "turn.start", 0, &json!({})),
            event(&yard, "plan.sent", 1, &written),
            event(&yard, "stage.active", 2, &written),
            event(
                &yard,
                "tool.start",
                3,
                &json!({ "tool": "Edit", "call": "e1", "spec": true }),
            ),
            event(&yard, "stage.active", 4, &written),
        ],
    );
    let text = session_file(&yard, "activity", "s1").unwrap();
    assert!(
        text.contains(
            "plan:\n  - started: 2026-01-01T10:00:01Z\n    ended: 2026-01-01T10:00:02Z\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "spec:\n  - started: 2026-01-01T10:00:03Z\n    ended: 2026-01-01T10:00:04Z\n"
        ),
        "{text}"
    );
}

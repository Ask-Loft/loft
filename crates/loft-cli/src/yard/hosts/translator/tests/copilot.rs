//! GitHub Copilot among the conformance hosts: the runtime's words for a session's start, the one
//! scenario its provider has, since its other hooks tell Yard of no activity.

use serde_json::{Value, json};

use super::hosts::{At, Happens};
use crate::yard::hosts::github_copilot;

/// The runtime's words for what `happens`.
pub fn hook(at: At, happens: Happens) -> Value {
    assert!(matches!(happens, Happens::SessionStarts));
    json!({
        "hook_event_name": "SessionStart",
        "session_id": at.session,
        "timestamp": "2026-01-01T00:00:00.000Z",
        "cwd": at.dir,
        "source": "new",
    })
}

/// What the runtime that sends `hook` is answered with.
pub fn answered(hook: &Value) -> Result<Value, String> {
    github_copilot::answer(hook.as_object().unwrap(), 7411).map_err(str::to_owned)
}

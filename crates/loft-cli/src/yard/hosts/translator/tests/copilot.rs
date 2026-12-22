//! GitHub Copilot among the conformance hosts: the runtime's words for what happens to a session's main
//! agent. It names no turn, whose prompt's time names it instead, and tells of no interruption. Its
//! stop is not judged and names no turn either, and an edit names one file, so the scenarios of a turn
//! held open, of a turn's late end and of an edit of several files are not its.

use serde_json::{Value, json};

use super::hosts::{At, Happens};
use crate::yard::hosts::github_copilot;

/// The time of the prompt that starts `turn`, by which its events name it.
pub fn time(turn: &str) -> String {
    let second = if turn == "turn-one" { 1 } else { 2 };
    format!("2026-01-01T00:00:0{second}.000Z")
}

/// The runtime's words for what `happens`.
pub fn hook(at: At, happens: Happens) -> Value {
    let (event, more) = match happens {
        Happens::SessionStarts => ("SessionStart", json!({"source": "new"})),
        Happens::SessionEnds => ("SessionEnd", json!({"reason": "complete"})),
        Happens::Prompt(words) => ("UserPromptSubmit", json!({ "prompt": words })),
        Happens::TurnEnds => ("Stop", json!({"stop_reason": "end_turn"})),
        Happens::Interrupted => ("ErrorOccurred", json!({})),
        Happens::SubagentStarts => ("SubagentStart", json!({})),
        Happens::SubagentEnds => ("SubagentStop", json!({})),
        Happens::Runs(call, line) => (
            "PreToolUse",
            json!({"tool_name": "Bash", "tool_use_id": call, "tool_input": {"command": line}}),
        ),
        Happens::Edits(call, paths) => (
            "PreToolUse",
            json!({"tool_name": "Edit", "tool_use_id": call, "tool_input": {"path": paths[0]}}),
        ),
        Happens::Ends(call, Some(true), gave) => (
            "PostToolUseFailure",
            json!({"tool_name": "Bash", "tool_use_id": call, "error": gave}),
        ),
        Happens::Ends(call, _, gave) => (
            "PostToolUse",
            json!({"tool_name": "Bash", "tool_use_id": call,
                "tool_result": {"result_type": "success", "text_result_for_llm": gave}}),
        ),
        Happens::Edited(call) => (
            "PostToolUse",
            json!({"tool_name": "Edit", "tool_use_id": call,
                "tool_result": {"result_type": "success", "text_result_for_llm": ""}}),
        ),
        Happens::Requested(..) => ("Notification", json!({})),
    };
    let mut hook = json!({
        "hook_event_name": event,
        "session_id": at.session,
        "timestamp": time(at.turn),
        "cwd": at.dir,
    });
    if let Some((id, _)) = at.subagent {
        hook["agent_id"] = json!(id);
    }
    super::hosts::merged(hook, more)
}

/// What the runtime that sends `hook` is answered with.
pub fn answered(hook: &Value) -> Result<Value, String> {
    github_copilot::answer(hook.as_object().unwrap(), 7411).map_err(str::to_owned)
}

//! A Claude Code session in which Yard Client waits, where `loft.yard` is `request` (the Feature
//! "Wait until a session asks for Yard"): its main agent is told so as it starts, the person's
//! command or the agent's load of the `assembly` skill asks for Yard, the agent's own load of the
//! `yard` skill is refused, and every other hook is answered with nothing.

use serde_json::{Value, json};

use super::BRIEFED;
use super::hook::Hook;
use crate::yard::session::request::opens_with;

/// The commands by which the person asks for Yard.
const COMMANDS: [&str; 2] = ["/loft:assembly", "/loft:yard"];

/// The skill whose load asks for Yard, and the one that is refused, as Claude Code names them.
const ASSEMBLY: &str = "loft:assembly";
const YARD: &str = "loft:yard";

/// What the main agent is told as its session starts.
const WAITS: &str = "Yard Client waits in this repository until the person asks for it with `/loft:assembly` or `/loft:yard`. Until then, work as you would without it: keep no Yard Log, and do not load the `yard` skill.";

/// Why the agent's own load of the `yard` skill is refused.
const REFUSED: &str = "Yard Client waits in this repository until the person asks for it, so the `yard` skill is not loaded. Work on without Yard Log; if the work would gain from it, tell the person that `/loft:yard` turns it on for this session, and `/loft:assembly` starts an Assembly.";

/// Whether `hook` asks for Yard: the person's prompt that opens with one of the commands, or an
/// agent's load of the `assembly` skill.
pub fn asks(hook: &Hook) -> bool {
    match hook.event() {
        "UserPromptSubmit" => hook
            .field("prompt")
            .is_some_and(|prompt| COMMANDS.iter().any(|command| opens_with(prompt, command))),
        "PreToolUse" => loaded(hook) == Some(ASSEMBLY),
        _ => false,
    }
}

/// Claude Code's output for a hook of a session that waits and does not ask with it.
pub fn answer(hook: &Hook) -> Value {
    match hook.event() {
        "SessionStart" if BRIEFED.contains(&hook.field("source").unwrap_or_default()) => {
            json!({"hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": WAITS,
            }})
        }
        "PreToolUse" if loaded(hook) == Some(YARD) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": REFUSED,
        }}),
        _ => json!({}),
    }
}

/// The skill a tool call of `hook` loads, where it loads one.
fn loaded(hook: &Hook) -> Option<&str> {
    if hook.field("tool_name") != Some("Skill") {
        return None;
    }
    hook.raw()["tool_input"]["skill"].as_str()
}

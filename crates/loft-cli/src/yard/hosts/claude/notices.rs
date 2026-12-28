//! The notices kept for a session about the other side of a split, as the Claude Yard hook gives
//! them (the Feature "Tell each side of a split what the other did"): at a session start that gives
//! the context, a prompt and a tool call's end of the session's main agent, together, the oldest
//! first, as additional context after any the hook gives. Each is given once, and a subagent's
//! hook leaves them kept; nothing starts a session or a turn to give them.

use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::hook::Hook;
use crate::yard::caller::notices;
use crate::yard::hosts::hook_replies;

/// The events of a main agent, beside a session start that gives the context, at which it is
/// given its session's notices.
const GIVEN: [&str; 2] = ["UserPromptSubmit", "PostToolUse"];

/// `reply`, Claude Code's answer to `hook`, with the notices kept for its session after the context
/// it gives, where `hook` is one of the session's main agent at which they are given and `reply`
/// can carry them; the notices given are kept no longer. An answer of another kind, as a denial,
/// leaves them for the next hook.
pub fn given(hook: &Hook, reply: Value) -> Value {
    let gives = hook.briefs() || GIVEN.contains(&hook.event());
    let context = reply["hookSpecificOutput"]["additionalContext"].as_str();
    if !gives || hook.is_subagent() || (context.is_none() && reply != json!({})) {
        return reply;
    }
    let Some(home) = Home::from_env() else {
        return reply;
    };
    let taken = notices::take(&home, &hook.agent()).unwrap_or_default();
    if taken.is_empty() {
        return reply;
    }
    let notices = taken.join("\n\n");
    let text = context.map_or_else(
        || notices.clone(),
        |context| format!("{context}\n\n{notices}"),
    );
    hook_replies::context(hook.event(), &text)
}

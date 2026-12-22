//! The answers that Claude Code's and Codex's command hooks read alike: context for the agent, and
//! what becomes of a guard's breach. The guards give a breach and what the repository's level makes
//! of it, in no host's words; each adapter encodes it, through these where its host reads the same
//! fields. The commands that take a native hook all end one way too ([`handled`]).

use serde_json::{Value, json};
use yardlog::strictness::Response;

use crate::finish::Finished;
use crate::json;
use crate::yard::session::guard::Judged;

/// Ends a hook command that answers its host `reply`: as `hookOutput` in the command's document
/// of `schema` where it prints one, or else alone.
pub fn handled(schema: &str, reply: &Value, as_json: bool) -> Finished {
    if as_json {
        let fields = json!({ "hookOutput": reply });
        json::print(&json::result(schema, "handled", fields, Vec::new()));
    } else {
        json::print(reply);
    }
    Finished::success("handled")
}

/// The output of a hook of `event` that hands the agent `text` as context.
pub fn context(event: &str, text: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}})
}

/// The output of a hook before a tool call that denies the call for `reason`.
pub fn denial(reason: &str) -> Value {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
}

/// The output of a hook before a tool call: a denial with the breach's words, or the words as
/// context; none where the breach is only kept.
pub fn before_tool(judged: &Judged) -> Option<Value> {
    let message = judged.breach.message();
    match judged.response() {
        Response::Refuse => Some(denial(&message)),
        Response::Tell => Some(context("PreToolUse", &message)),
        Response::Record => None,
    }
}

/// The output of a hook as a turn would end: the turn kept going with the breach's words where
/// the guard refuses its end. Each adapter gives its host's words for a breach it only tells of.
pub fn before_stop(judged: &Judged) -> Option<Value> {
    judged
        .refuses()
        .then(|| json!({"decision": "block", "reason": judged.breach.message()}))
}

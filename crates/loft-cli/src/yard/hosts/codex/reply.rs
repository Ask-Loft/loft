//! What the hook answers in Codex's words. The context goes through native additionalContext: as a
//! session or subagent starts, the caller's briefing, which its read records as the caller's
//! last, followed only by the caller's arguments and whether decision notifications reach it;
//! with each later prompt, only whether they do; and where Yard Client waits to be asked, only
//! that it waits. A guard's breach is a denial with its reason at `enforce`, the hook's context at
//! `warn`, and nothing at `record`.

use std::fmt::Write as _;

use serde_json::{Value, json};
use yardlog::strictness::Response;

use super::Result;
use super::commands::Caller;
use super::hook::{Hook, HookKind};
use crate::yard::hosts::hook_replies;
use crate::yard::page::briefing::clipped;
use crate::yard::session::guard::Judged;
use crate::yard::session::request;

/// The context as the caller starts, from the read of its `briefing`.
pub fn start(hook: &Hook, caller: &Caller, briefing: &Result<String>) -> Value {
    let mut text = match briefing {
        Ok(text) => text.clone(),
        Err(error) => format!("Yard is unavailable: {}", clipped(error, 400)),
    };
    let arguments: Vec<String> = caller
        .args()
        .into_iter()
        .map(|argument| clipped(&argument, 128))
        .collect();
    let _ = writeln!(
        text,
        "\nYard caller: {}. Use these arguments for Yard commands.",
        arguments.join(" ")
    );
    text.push_str(notifications(hook, caller));
    hook_replies::context(hook.name(), &text)
}

/// The context with a later prompt: whether decision notifications reach the caller, and each
/// breach the guards told of as the last turn ended.
pub fn prompt(hook: &Hook, caller: &Caller, told: &str) -> Value {
    let text = format!("{}{told}", notifications(hook, caller));
    hook_replies::context(hook.name(), &text)
}

/// The context as a session starts in which Yard Client waits until a prompt names the skill
/// `asked_by`.
pub fn waiting(hook: &Hook, asked_by: &str) -> Value {
    hook_replies::context(hook.name(), &request::waiting(&format!("`{asked_by}`")))
}

fn notifications(hook: &Hook, caller: &Caller) -> &'static str {
    let delivery = super::state::Files::of_session(hook.session())
        .and_then(|files| files.read())
        .map(|s| s.notifications.availability(caller.thread()))
        .unwrap_or_default();
    match delivery {
        super::notification_state::Availability::Available => {
            "Yard decision notifications are available; after submitting, you may end the turn while the worker monitors the decision."
        }
        super::notification_state::Availability::Uncertain => {
            "Yard decision notification delivery is uncertain; unread work is retried after receipt checks, with an exceptional duplicate possible."
        }
        _ => {
            "Yard decision notifications are unavailable; use explicit Yard waiting while a decision is needed."
        }
    }
}

/// Codex's output for a breach: a denial, context, a turn kept going, the host's message as a
/// turn ends, which is the one field of Codex's `Stop` output that carries words without keeping
/// the turn going and which Codex shows the person as a warning, or nothing. The model hears a
/// breach told at a turn's end with the next prompt's context.
pub fn guarded(hook: &Hook, judged: &Judged) -> Option<Value> {
    match (hook.kind(), judged.response()) {
        (HookKind::PreToolUse, _) => hook_replies::before_tool(judged),
        (HookKind::Stop, Response::Tell) => Some(json!({"systemMessage": judged.breach.message()})),
        (HookKind::Stop, _) => hook_replies::before_stop(judged),
        _ => None,
    }
}

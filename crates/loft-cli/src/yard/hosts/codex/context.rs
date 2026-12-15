//! The context the hook gives through native additionalContext: as a session or subagent
//! starts, the caller's briefing, which its read records as the caller's last, followed only by
//! the caller's arguments and whether decision notifications reach it; with each later prompt,
//! only whether they do; and where Yard Client waits to be asked, only that it waits.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::Result;
use super::commands::Caller;
use super::translate::Hook;
use crate::yard::page::briefing::clipped;

/// The context as the caller starts, from the read of its `briefing`.
pub fn start(hook: &Hook, caller: &Caller, briefing: &Result<Value>) -> Value {
    let mut text = match briefing {
        Ok(doc) => doc["context"]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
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
    output(hook, &text)
}

/// The context with a later prompt: whether decision notifications reach the caller, and each
/// breach the guards told of as the last turn ended.
pub fn prompt(hook: &Hook, caller: &Caller, told: &[String]) -> Value {
    let mut text = notifications(hook, caller).to_owned();
    for breach in told {
        text.push('\n');
        text.push_str(breach);
    }
    output(hook, &text)
}

/// The context as a session starts in which Yard Client waits until a prompt names the skill
/// `asked_by`.
pub fn waiting(hook: &Hook, asked_by: &str) -> Value {
    let text = format!(
        "Yard Client waits in this repository until the person asks for it with `{asked_by}`. Until then, work as you would without it: keep no Yard Log, and do not use the `yard` skill."
    );
    output(hook, &text)
}

fn output(hook: &Hook, text: &str) -> Value {
    json!({"hookSpecificOutput":{"hookEventName":hook.name(),"additionalContext":text}})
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

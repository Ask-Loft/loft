//! Native lifecycle is authoritative for arming, cancellation and receipts of our own nudges.

use crate::yard::hosts::codex::commands::Caller;
use crate::yard::hosts::codex::hook::{Hook, HookKind};
use crate::yard::hosts::codex::notification_state::{Ledger, Lifecycle, Route};

#[derive(PartialEq, Eq)]
pub enum Disposition {
    Ordinary,
    Notification,
    Canceled,
}

pub fn record(hook: &Hook, caller: Option<&Caller>, ledger: &mut Ledger) -> Disposition {
    let Some(caller) = caller else {
        return Disposition::Ordinary;
    };
    let thread = caller.thread();
    let route = Route {
        caller: caller.clone(),
        thread: thread.into(),
        directory: hook.dir().into(),
    };
    let event = match hook.kind() {
        HookKind::SessionStart | HookKind::SubagentStart => Lifecycle::Start,
        HookKind::UserPromptSubmit => {
            let prompt = hook.0["prompt"].as_str().unwrap_or_default();
            let disposition = match ledger.receive_prompt(thread, prompt) {
                Some(true) => Disposition::Notification,
                Some(false) => return Disposition::Canceled,
                None => {
                    ledger.observe(route, Lifecycle::UserPrompt);
                    Disposition::Ordinary
                }
            };
            // Whether the person or a notification prompted it, the turn is the caller's now.
            ledger.prompted(thread, hook.0["turn_id"].as_str());
            return disposition;
        }
        HookKind::Interrupt | HookKind::SubagentStop => Lifecycle::Disarm,
        HookKind::SessionEnd => Lifecycle::EndSession,
        _ => Lifecycle::Other,
    };
    ledger.observe(route, event);
    Disposition::Ordinary
}

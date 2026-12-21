//! Each command hook through the Yard translator: what it comes to in the session's activity,
//! which events it posts, and Claude Code's native answer. The translator judges each edit, each
//! `git commit` and each main agent's turn's end as it does every provider's, keeps the
//! session's plan mode, each agent's answer to whether `spec/` holds a change and the commits
//! checked out before its shell calls in `~/.yard/claude/activity/<session>.json`, and gives the
//! briefing. The command hooks post only what the Loft mod cannot hear, under Claude Code's
//! built-in guard as anywhere: a breach, an answer for `spec/`, plan mode and a compaction. The
//! mod tells the turns, the tool calls, the requests and the subagents.
//!
//! What stays Claude Code's own is here: the hand-off of a session after `/clear` or a resume,
//! the start of plan mode by `EnterPlanMode`, the page's decision of a plan, and a turn kept going
//! once by `stop_hook_active`, which Claude Code gives in place of a turn's id.

use std::fs;

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::guards::Response;

use super::hook::Hook;
use super::store::{ACTIVITY, Store};
use super::{handoff, legacy, plan};
use crate::yard::hosts::hook_replies;
use crate::yard::hosts::translator::{self, Activity};
use crate::yard::session::guard::Judged;

/// What the context adds to the briefing for Claude Code: the tool the agent reads with.
const FOOTER: &str = "Read Yard Log with `yard_read` before writing.";

/// The session start sources that give the context: every one but a compaction's.
const BRIEFED: [&str; 4] = ["startup", "resume", "clear", "fork"];

/// The kinds of the events the command hooks post.
const POSTED: [&str; 5] = [
    "guard",
    "spec.state",
    "plan.start",
    "plan.end",
    "compaction",
];

/// A hook's native answer, and the events it posts, in order.
pub struct Answered {
    pub reply: Value,
    pub events: Vec<Value>,
}

impl Answered {
    fn nothing() -> Self {
        Self::reply(json!({}))
    }

    const fn reply(reply: Value) -> Self {
        Self {
            reply,
            events: Vec::new(),
        }
    }
}

/// Claude Code's answer to `hook`, run by the Claude Code process `host_pid` where it is given,
/// with the page server on `port` where none runs, and what it posts: nothing where the hook asks
/// for nothing or cannot be served, and where its working tree does not use Loft, before
/// anything is read or written for it.
pub fn answer(hook: &Hook, host_pid: Option<u32>, port: u16) -> Answered {
    let Ok(at) = crate::yard::now() else {
        return Answered::nothing();
    };
    let startup = (hook.event() == "SessionStart"
        && hook.field("source") == Some("startup")
        && !hook.is_subagent())
    .then(crate::yard::serve::Startup::observe)
    .flatten();
    if !served(hook, host_pid, at) {
        return Answered::nothing();
    }
    if hook.event() == "SessionEnd" && !hook.is_subagent() {
        if let Some(pid) = host_pid {
            let _ = handoff::leave(hook, pid, at);
        }
        forget(hook);
        return Answered::nothing();
    }
    let translated = translate(hook);
    let judged = translated.as_ref().and_then(|t| t.judged.as_ref());
    let reply = match hook.event() {
        "SessionStart" => {
            let source = hook.field("source").unwrap_or_default();
            if BRIEFED.contains(&source) {
                if let Some(startup) = startup.filter(|_| hook.scene().uses_loft()) {
                    let _ = startup.admit(yardlog::actor::act::CLAUDE_CODE, hook.session());
                }
                if let Some(pid) = host_pid {
                    let _ = handoff::take(hook, pid, at);
                }
                context(hook, port)
            } else {
                json!({})
            }
        }
        "SubagentStart" => context(hook, port),
        "PreToolUse" => judged
            .and_then(hook_replies::before_tool)
            .unwrap_or_else(|| json!({})),
        "Stop" => judged.map_or_else(|| json!({}), before_stop),
        "PermissionRequest" => plan::decide(hook, port),
        _ => json!({}),
    };
    let mut events: Vec<Value> = translated
        .map(|translated| translated.events)
        .unwrap_or_default()
        .into_iter()
        .filter(|event| POSTED.iter().any(|kind| event["kind"] == *kind))
        .collect();
    if hook.enters_plan() && !events.iter().any(|event| event["kind"] == "plan.start") {
        let agent = hook.agent();
        let dir = hook.scene().dir();
        events.push(translator::event("plan.start", &agent, dir, None, at));
    }
    Answered { reply, events }
}

/// What `hook` comes to through the translator, under the lock of the session's activity: none
/// where it reports nothing the translator hears, or no home keeps the activity.
fn translate(hook: &Hook) -> Option<translator::Translated> {
    let observation = hook.observation()?;
    let store = Store::of_home()?;
    let path = store.of_session(ACTIVITY, hook.session());
    // Where what was kept before cannot be carried on, the hook is not translated from nothing.
    legacy::carry(&store, hook.session(), &path).ok()?;
    let seen: Activity = Store::peek_at(&path);
    let held = || (Vec::new(), Vec::new());
    let prepared = translator::prepare(&observation, &seen, &held);
    let translated = store.change(&path, |activity: &mut Activity| {
        prepared.translate(activity)
    });
    translated.ok()?.ok()
}

/// Forgets what the translator kept of the session as it ends.
fn forget(hook: &Hook) {
    if let Some(store) = Store::of_home() {
        let _ = fs::remove_file(store.of_session(ACTIVITY, hook.session()));
        legacy::forget(&store, hook.session());
    }
}

/// Claude Code's output for a breach as a main agent's turn would end: the turn kept going with
/// the breach's words where the guard refuses its end, the words handed to the model where it
/// tells of it, and nothing where it only keeps it.
fn before_stop(judged: &Judged) -> Value {
    match judged.response() {
        Response::Tell => json!({"hookSpecificOutput": {
            "hookEventName": "Stop",
            "additionalContext": judged.breach.message(),
        }}),
        _ => hook_replies::before_stop(judged).unwrap_or_else(|| json!({})),
    }
}

/// Whether Yard Client serves `hook`: where its agent's working tree uses Loft, or where it
/// starts a session that continues one Yard Client served, whose hand-off is not yet taken.
fn served(hook: &Hook, host_pid: Option<u32>, at: Time) -> bool {
    hook.scene().uses_loft()
        || (hook.event() == "SessionStart"
            && host_pid.is_some_and(|pid| handoff::pending(hook, pid, at)))
}

/// The calling agent's briefing as context, followed by the line that tells it how to read Yard
/// Log; empty where Yard Log cannot be read.
fn context(hook: &Hook, port: u16) -> Value {
    let Ok(text) = translator::briefing(&hook.agent(), hook.scene().dir(), port) else {
        return json!({});
    };
    json!({"hookSpecificOutput": {
        "hookEventName": hook.event(),
        "additionalContext": format!("{text}\n{FOOTER}"),
    }})
}

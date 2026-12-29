//! Each command hook through the Yard translator: what it comes to in the session's activity,
//! which events it posts, and Claude Code's native answer. The translator judges each edit, each
//! `git commit` and each main agent's turn's end as it does every provider's, keeps the
//! session's plan mode, each agent's answer to whether `spec/` holds a change, the commits
//! checked out before its shell calls and the runs of declared checks those started in `~/.yard/claude/activity/<session>.json`
//! ([`super::session`]), and gives the briefing, and after it the notices kept for the session
//! ([`super::notices`]). A judgment needs none of it kept. The command
//! hooks post only what the Loft mod cannot hear, under Claude Code's
//! built-in guard as anywhere: a breach, an answer for `spec/`, plan mode, a compaction and the
//! programs of an Assembly's shell call that runs no declared check. The
//! mod tells the turns, the tool calls, the requests and the subagents.
//!
//! What stays Claude Code's own is here: the hand-off of a session after `/clear` or a resume,
//! the start of plan mode by `EnterPlanMode`, the page's decision of a plan, and a turn kept going
//! once by `stop_hook_active`, which Claude Code gives in place of a turn's id.

use std::fs;

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::strictness::Response;

use super::hook::Hook;
use super::session::Session;
use super::store::{ACTIVITY, Store};
use super::{handoff, legacy, notices, observations, plan, waiting};
use crate::yard::hosts::hook_replies;
use crate::yard::hosts::translator::{self, Acts};
use crate::yard::serve::Startup;
use crate::yard::session::guard::Judged;

/// What the context adds to the briefing for Claude Code: the tool the agent reads with.
const FOOTER: &str = "Read Yard Log with `yard_read` before writing.";

/// The kinds of the events the command hooks post, whatever the mod posts.
const POSTED: [&str; 6] = [
    "guard",
    "spec.state",
    "plan.start",
    "plan.end",
    "compaction",
    "shell",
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

/// The process that ran a hook and what it answers with: the Claude Code process, where it is
/// given, and the page server's port where none runs.
#[derive(Clone, Copy)]
struct Run {
    host_pid: Option<u32>,
    port: u16,
    at: Time,
}

/// Claude Code's answer to `hook`, run by the Claude Code process `host_pid` where it is given,
/// with the page server on `port` where none runs, and what it posts: nothing where the hook asks
/// for nothing or cannot be served, and where its working tree does not use Loft, before
/// anything is read or written for it; and what a session in which Yard Client waits is told.
pub fn answer(hook: &Hook, host_pid: Option<u32>, port: u16) -> Answered {
    let Ok(at) = crate::yard::now() else {
        return Answered::nothing();
    };
    let run = Run { host_pid, port, at };
    // A session's start is observed before its working tree is checked, so that a later stop wins.
    let startup = (hook.event() == "SessionStart"
        && hook.field("source") == Some("startup")
        && !hook.is_subagent())
    .then(Startup::observe)
    .flatten();
    if hook.renews() {
        observations::release(hook.session());
    }
    if continues_served(hook, run) {
        // A startup continues no session.
        return told(hook, serve(hook, run, None));
    }
    match heard(hook) {
        (Acts::Off, _) => Answered::nothing(),
        (Acts::Waits(_), _) if waiting::asks(hook) => told(hook, asked(hook, run)),
        (Acts::Waits(_), _) => Answered::reply(waiting::answer(hook)),
        (Acts::On(_), true) => told(hook, briefed(hook, run)),
        (Acts::On(_), false) => told(hook, serve(hook, run, startup)),
    }
}

/// `answered`, with the notices kept for the session of `hook` given where it gives them.
fn told(hook: &Hook, mut answered: Answered) -> Answered {
    answered.reply = notices::given(hook, answered.reply);
    answered
}

/// What Yard Client does for the agent of `hook`, and whether its prompt has it served from now on:
/// one that an agent sent through T3 Code links the session to its launcher.
fn heard(hook: &Hook) -> (Acts, bool) {
    let prompt = hook.field("prompt");
    let prompted = || {
        let store = Store::of_home();
        store.is_some_and(|store| {
            let kept = store.of_session(ACTIVITY, hook.session());
            Store::peek_at::<Session>(&kept).prompted()
        })
    };
    let prompt = prompt.filter(|_| hook.event() == "UserPromptSubmit");
    hook.scene().heard(prompt, prompted)
}

/// Claude Code's answer to the `hook` by which its session asks for Yard: the session is recorded
/// as one that asked, the hook is served as any other of it, and the agent is given the briefing
/// a session start gives. Nothing where the session cannot be recorded, since its later hooks
/// would not be served.
fn asked(hook: &Hook, run: Run) -> Answered {
    if hook.scene().ask().is_err() {
        return Answered::nothing();
    }
    briefed(hook, run)
}

/// Claude Code's answer to a `hook` from which on its session, which waited until now, is served: the
/// one it gives any other, with the briefing a session start gives.
fn briefed(hook: &Hook, run: Run) -> Answered {
    let mut answered = serve(hook, run, None);
    if answered.reply == json!({}) {
        answered.reply = context(hook, run.port);
    }
    answered
}

/// Claude Code's answer to a `hook` that Yard Client serves; a session's `startup`, where its
/// working tree uses Loft, lets automatic starts of the page server go on.
fn serve(hook: &Hook, run: Run, startup: Option<Startup>) -> Answered {
    let Run { host_pid, port, at } = run;
    if hook.event() == "SessionEnd" && !hook.is_subagent() {
        if let Some(pid) = host_pid {
            let _ = handoff::leave(hook, pid, at);
        }
        forget(hook);
        return Answered::nothing();
    }
    let came = translate(hook, at);
    let translated = came.as_ref().map(|came| &came.translated);
    let judged = translated.and_then(|translated| translated.judged.as_ref());
    let refused = translated.and_then(|translated| translated.refused.as_ref());
    let reply = match hook.event() {
        "SessionStart" if hook.briefs() => {
            if let Some(startup) = startup {
                let _ = startup.admit(yardlog::actor::act::CLAUDE_CODE, hook.session());
            }
            if let Some(pid) = host_pid {
                let _ = handoff::take(hook, pid, at);
            }
            context(hook, port)
        }
        "SubagentStart" => context(hook, port),
        "PreToolUse" => refused
            .map(|reason| hook_replies::denial(reason))
            .or_else(|| judged.and_then(hook_replies::before_tool))
            .unwrap_or_else(|| json!({})),
        "Stop" => judged.map_or_else(|| json!({}), before_stop),
        "PermissionRequest" => plan::decide(hook, port),
        _ => json!({}),
    };
    let entered = hook.enters_plan() && came.as_ref().is_some_and(|came| came.kept);
    let mut events: Vec<Value> = came
        .map(|came| came.translated.events)
        .unwrap_or_default()
        .into_iter()
        .filter(posts)
        .collect();
    if entered && !events.iter().any(|event| event["kind"] == "plan.start") {
        let agent = hook.agent();
        let dir = hook.scene().dir();
        events.push(translator::event("plan.start", &agent, dir, None, at));
    }
    Answered { reply, events }
}

/// What a hook came to, and whether the session's activity keeps it.
struct Came {
    translated: translator::Translated,
    kept: bool,
}

/// What `hook` comes to through the translator, under the lock of the session's activity: none
/// where it reports nothing the translator hears. Where the activity cannot be kept, what the
/// guards made of the hook stands all the same, and so does a compaction, which nothing kept
/// tells; a change of plan mode or of the answer for `spec/` is left to the next hook that keeps
/// it, so that it is told once. The activity keeps the session's first call of one of Yard's
/// tools, heard at `at`.
fn translate(hook: &Hook, at: Time) -> Option<Came> {
    let observation = hook.observation()?;
    let agent = hook.agent();
    let store = Store::of_home();
    let place = store.as_ref().and_then(|store| {
        let path = store.of_session(ACTIVITY, hook.session());
        // What was kept before stays where it is until it can be carried on.
        let carried = legacy::carry(store, hook.session(), &path);
        carried.ok().map(|()| (store, path))
    });
    let mut seen: Session = place
        .as_ref()
        .map(|(_, path)| Store::peek_at(path))
        .unwrap_or_default();
    let mut prepared = Some(seen.prepare(&observation));
    let mut translate = |session: &mut Session| {
        session.heard(&observation.moment, at);
        let prepared = prepared.take()?;
        session
            .translate(prepared, (&agent, &observation.moment))
            .ok()
    };
    let mut came = None;
    let kept = place.is_some_and(|(store, path)| {
        let changed = store.change(&path, |session| came = translate(session));
        changed.is_ok()
    });
    let mut translated = came.or_else(|| translate(&mut seen))?;
    if !kept {
        let stands = |event: &Value| event["kind"] == "guard" || event["kind"] == "compaction";
        translated.events.retain(stands);
    }
    Some(Came { translated, kept })
}

/// Whether the command hooks post `event`: one of [`POSTED`], or the edit under `spec/` a call
/// without an id made, which the mod, whose events each name their call, cannot tell.
fn posts(event: &Value) -> bool {
    let unnamed = event["kind"] == "tool.start" && event.get("call").is_none();
    unnamed || POSTED.iter().any(|kind| event["kind"] == *kind)
}

/// Forgets what the translator kept of the session as it ends, once the end of each run that Yard
/// Log could not take before is told it a last time.
fn forget(hook: &Hook) {
    if let Some(store) = Store::of_home() {
        let path = store.of_session(ACTIVITY, hook.session());
        if let Some(observation) = hook.observation() {
            Store::peek_at::<Session>(&path).settle(&observation);
        }
        let _ = fs::remove_file(path);
        legacy::forget(&store, hook.session());
    }
}

/// Claude Code's output for a breach as a main agent's turn would end: the turn kept going with
/// the breach's words where the guard refuses its end, the words handed to the model where it
/// tells of it, and nothing where it only keeps it.
fn before_stop(judged: &Judged) -> Value {
    match judged.response() {
        Response::Tell => hook_replies::context("Stop", &judged.breach.message()),
        _ => hook_replies::before_stop(judged).unwrap_or_else(|| json!({})),
    }
}

/// Whether `hook` starts a session that continues one Yard Client served, whose hand-off is not
/// yet taken: it is served whatever its working tree holds.
fn continues_served(hook: &Hook, run: Run) -> bool {
    hook.event() == "SessionStart"
        && run
            .host_pid
            .is_some_and(|pid| handoff::pending(hook, pid, run.at))
}

/// The calling agent's briefing as context, followed by the line that tells it how to read Yard
/// Log; empty where Yard Log cannot be read.
fn context(hook: &Hook, port: u16) -> Value {
    let Ok(text) = translator::briefing(&hook.agent(), hook.scene().dir(), port) else {
        return json!({});
    };
    hook_replies::context(hook.event(), &format!("{text}\n{FOOTER}"))
}

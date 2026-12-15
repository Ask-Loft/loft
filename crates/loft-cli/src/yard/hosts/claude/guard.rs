//! The guards in Claude Code's command hooks (the Feature "Guard each mode"): before a tool call
//! that edits a file or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once at `enforce`, and the breach is
//! handed to the model at `warn`. Each breach is posted as a `guard` event of the agent, at every
//! level. Before a shell call that no breach stops, the commit checked out is kept in
//! `~/.yard/claude/heads/<session>/<call>`, for at most 64 calls of a session, and after it a
//! commit made since that holds `spec/` and other files is recorded.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::strictness::Response;

use super::acting;
use super::hook::Hook;
use super::store::{HEADS, Store};
use crate::yard::session::consult::{commands_of, git_commit};
use crate::yard::session::guard::{self, Before, Call, Judged, Watched};

/// The most shell calls whose commit a session keeps at once.
const WATCHED: usize = 64;

/// The tools whose input names the one file they edit, and the field that names it.
const EDITS: [(&str, &str); 4] = [
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("Write", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// Claude Code's output for a `PreToolUse` hook: a denial, context or nothing. A shell call that
/// would write to Yard Log as another agent is denied before any rule is asked; one that no breach
/// stops or tells of is watched.
pub fn before_tool(hook: &Hook, at: Time) -> Value {
    if let Some(reason) = acting::refusal(hook) {
        return guard::denial(&reason);
    }
    let (call, watched) = tool_call(hook);
    let judged = call.and_then(|call| judged(hook, at, call));
    if let Some(before) = watched.and_then(|watched| guard::before(judged.as_ref(), &watched)) {
        let _ = keep_head(hook, &before);
    }
    // A run of a declared check starts only where no guard refuses its call.
    if judged
        .as_ref()
        .is_none_or(|judged| judged.response() != Response::Refuse)
    {
        super::runs::start(hook, at);
    }
    judged
        .and_then(|judged| judged.before_tool())
        .unwrap_or_else(|| json!({}))
}

/// Claude Code's output for a `Stop` hook: a main agent's turn kept going once, the breach handed
/// to the model where the guard tells of it, or nothing.
pub fn before_stop(hook: &Hook, at: Time) -> Value {
    if hook.is_subagent() {
        return json!({});
    }
    let kept_going = hook.raw()["stop_hook_active"].as_bool() == Some(true);
    let Some(judged) = judged(hook, at, Call::TurnEnd { kept_going }) else {
        return json!({});
    };
    match judged.response() {
        Response::Tell => json!({"hookSpecificOutput": {
            "hookEventName": "Stop",
            "additionalContext": judged.breach.message(),
        }}),
        _ => judged.before_stop().unwrap_or_else(|| json!({})),
    }
}

/// The `guard` events of the commits a watched shell call made, where `hook` ends one, that hold
/// files under `spec/` and files elsewhere.
pub fn after_tool(hook: &Hook, at: Time) -> Vec<Value> {
    let Some(path) = head_file(hook) else {
        return Vec::new();
    };
    let kept = fs::read(&path).ok();
    let _ = fs::remove_file(&path);
    let Some(before) = kept.and_then(|kept| serde_json::from_slice::<Before>(&kept).ok()) else {
        return Vec::new();
    };
    let agent = hook.agent();
    guard::after(&agent, &before)
        .iter()
        .map(|judged| judged.event(&agent, hook.dir(), at))
        .collect()
}

/// Forgets the commits kept for the session's calls as it ends.
pub fn forget(hook: &Hook) {
    if let Some(store) = Store::of_home() {
        store.forget_session(HEADS, hook.session());
    }
}

/// Keeps `before` for the shell call `hook` starts, and of the session's calls only the newest
/// [`WATCHED`]: a call whose end no hook hears, as one the person denies or interrupts, leaves
/// its file behind.
fn keep_head(hook: &Hook, before: &Before) -> Option<()> {
    let path = head_file(hook)?;
    let session = path.parent()?;
    fs::create_dir_all(session).ok()?;
    fs::write(&path, serde_json::to_vec(before).ok()?).ok()?;
    // The files are ordered by when they were written, which tells no time of its own.
    let mut kept: Vec<_> = fs::read_dir(session)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            Some((entry.metadata().ok()?.modified().ok()?, entry.path()))
        })
        .collect();
    kept.sort();
    let over = kept.len().saturating_sub(WATCHED);
    for (_, old) in &kept[..over] {
        let _ = fs::remove_file(old);
    }
    Some(())
}

/// The file that keeps the commit checked out before the shell call of `hook`.
fn head_file(hook: &Hook) -> Option<PathBuf> {
    if hook.field("tool_name")? != "Bash" {
        return None;
    }
    let call = hook.field("tool_use_id")?;
    Some(Store::of_home()?.call_file(HEADS, hook.session(), call))
}

/// The breach `call` of the hook's agent makes, posted as a `guard` event.
fn judged(hook: &Hook, at: Time, call: Call) -> Option<Judged> {
    let agent = hook.agent();
    let judged = guard::judge_call(&agent, hook.dir(), call)?;
    crate::yard::page::post::to_running(&judged.event(&agent, hook.dir(), at));
    Some(judged)
}

/// What the tool call `hook` starts, for the guards: an edit of the file it names, a
/// `git commit` it runs, or any other call but one that only reads Yard Log or resumes the
/// Assembly; and for a shell call, the directory to watch.
fn tool_call(hook: &Hook) -> (Option<Call>, Option<Watched>) {
    let Some(tool) = hook.field("tool_name") else {
        return (None, None);
    };
    let input = &hook.raw()["tool_input"];
    if let Some((_, field)) = EDITS.iter().find(|(name, _)| *name == tool) {
        let edit = input[*field]
            .as_str()
            .map(|path| Call::Edit(vec![PathBuf::from(path)]));
        return (edit, None);
    }
    if tool != "Bash" {
        let other = !guard::reads_or_resumes_tool(tool, input);
        return (other.then_some(Call::Tool), None);
    }
    let Some(command) = input["command"].as_str() else {
        return (Some(Call::Tool), None);
    };
    let dir = hook.dir().display().to_string();
    let commands = commands_of(command);
    let (call, watched) = guard::shell_call(git_commit(&commands, &dir), &commands, hook.dir());
    (call, Some(watched))
}

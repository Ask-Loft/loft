//! The guards in Claude Code's command hooks (the Feature "Guard each mode"): before a tool call
//! that edits a file or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once. Each breach is posted as a
//! `guard` event of the agent, at every level. Before a shell call that runs no commit the guard
//! reads whole, the commit checked out is kept in `~/.yard/claude/heads.json` by the session and
//! the call, and after it a commit made since that holds `spec/` and other files is recorded.

use std::path::PathBuf;

use serde_json::{Value, json};
use yardlog::Time;

use super::hook::Hook;
use super::store::{HEADS, Store};
use crate::yard::consult::{commands_of, git_commit};
use crate::yard::guard::{self, Before, Call, Judged};

/// The tools whose input names the one file they edit, and the field that names it.
const EDITS: [(&str, &str); 4] = [
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("Write", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// Claude Code's output for a `PreToolUse` hook: a denial, context or nothing. A shell call
/// whose commit no breach stops before it runs is watched, where the guard does not read its
/// commit whole.
pub fn before_tool(hook: &Hook, at: Time) -> Value {
    let (call, watched) = tool_call(hook);
    let judged = call.and_then(|call| judged(hook, at, call));
    if judged.is_none()
        && let Some(dir) = watched
    {
        let _ = keep_head(hook, &dir);
    }
    judged
        .and_then(|judged| judged.before_tool())
        .unwrap_or_else(|| json!({}))
}

/// The `guard` event of the commit a watched shell call made, where `hook` ends one and the
/// commit holds files under `spec/` and files elsewhere.
pub fn after_tool(hook: &Hook, at: Time) -> Option<Value> {
    let key = call_key(hook)?;
    let store = Store::of_home().filter(|store| store.holds(HEADS))?;
    let kept = store.update(HEADS, |heads| heads.remove(&key)).ok()??;
    let before: Before = serde_json::from_value(kept).ok()?;
    let agent = hook.agent();
    let judged = guard::after(&agent, &before)?;
    Some(judged.event(&agent, hook.dir(), at))
}

/// Forgets the commits kept for the session's calls as it ends.
pub fn forget(hook: &Hook) -> Result<(), String> {
    let Some(store) = Store::of_home().filter(|store| store.holds(HEADS)) else {
        return Ok(());
    };
    let session = format!("{}/", hook.session());
    store.update(HEADS, |heads| {
        heads.retain(|key, _| !key.starts_with(&session));
    })
}

/// Keeps the commit checked out in `dir` before the shell call `hook` starts.
fn keep_head(hook: &Hook, dir: &std::path::Path) -> Result<(), String> {
    let (Some(key), Some(store)) = (call_key(hook), Store::of_home()) else {
        return Ok(());
    };
    let Some(before) = guard::before(dir) else {
        return Ok(());
    };
    let value = serde_json::to_value(before).map_err(|error| error.to_string())?;
    store.update(HEADS, |heads| {
        heads.insert(key, value);
    })
}

/// The key of a shell call: its session and its tool use id.
fn call_key(hook: &Hook) -> Option<String> {
    if hook.field("tool_name")? != "Bash" {
        return None;
    }
    Some(format!("{}/{}", hook.session(), hook.field("tool_use_id")?))
}

/// Claude Code's output for a `Stop` hook: a main agent's turn kept going once, or nothing.
pub fn before_stop(hook: &Hook, at: Time) -> Value {
    if hook.is_subagent() {
        return json!({});
    }
    let kept_going = hook.raw()["stop_hook_active"].as_bool() == Some(true);
    judged(hook, at, Call::TurnEnd { kept_going })
        .and_then(|judged| judged.before_stop())
        .unwrap_or_else(|| json!({}))
}

/// The breach `call` of the hook's agent makes, posted as a `guard` event.
fn judged(hook: &Hook, at: Time, call: Call) -> Option<Judged> {
    let agent = hook.agent();
    let judged = guard::judge_call(&agent, hook.dir(), call)?;
    crate::yard::post::to_running(&judged.event(&agent, hook.dir(), at));
    Some(judged)
}

/// What the tool call `hook` starts, for the guards: an edit of the file it names, or a
/// `git commit` it runs; and for a shell call, the directory to watch where the guard does not
/// read its commit whole.
fn tool_call(hook: &Hook) -> (Option<Call>, Option<PathBuf>) {
    let Some(tool) = hook.field("tool_name") else {
        return (None, None);
    };
    let input = &hook.raw()["tool_input"];
    if let Some((_, field)) = EDITS.iter().find(|(name, _)| *name == tool) {
        let call = input[*field]
            .as_str()
            .map(|path| Call::Edit(vec![PathBuf::from(path)]));
        return (call, None);
    }
    let (true, Some(command)) = (tool == "Bash", input["command"].as_str()) else {
        return (None, None);
    };
    let commands = commands_of(command);
    let dir = hook.dir().display().to_string();
    guard::shell_call(git_commit(&commands, &dir), hook.dir())
}

//! The guards in Claude Code's command hooks (the Feature "Guard each mode"): before a tool call
//! that edits a file or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once. Each breach is posted as a
//! `guard` event of the agent, at every level.

use std::path::PathBuf;

use serde_json::{Value, json};
use yardlog::Time;

use super::hook::Hook;
use crate::yard::consult::{commands_of, git_commit};
use crate::yard::guard::{self, Call, Judged};

/// The tools whose input names the one file they edit, and the field that names it.
const EDITS: [(&str, &str); 4] = [
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("Write", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// Claude Code's output for a `PreToolUse` hook: a denial, context or nothing.
pub fn before_tool(hook: &Hook, at: Time) -> Value {
    tool_call(hook)
        .and_then(|call| judged(hook, at, call))
        .and_then(|judged| judged.before_tool())
        .unwrap_or_else(|| json!({}))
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
/// `git commit` it runs.
fn tool_call(hook: &Hook) -> Option<Call> {
    let tool = hook.field("tool_name")?;
    let input = &hook.raw()["tool_input"];
    if let Some((_, field)) = EDITS.iter().find(|(name, _)| *name == tool) {
        return Some(Call::Edit(vec![PathBuf::from(input[*field].as_str()?)]));
    }
    if tool != "Bash" {
        return None;
    }
    let commands = commands_of(input["command"].as_str()?);
    let dir = hook.dir().display().to_string();
    git_commit(&commands, &dir).map(Call::Commit)
}

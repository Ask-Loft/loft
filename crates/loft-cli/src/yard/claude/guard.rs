//! The guards in Claude Code's command hooks (the Feature "Guard each mode"): before a tool call
//! that edits a file or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once. Each breach is posted as a
//! `guard` event of the agent, at every level.

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::Time;
use yardlog::guards::{Action, File, Response};
use yardlog_store::home::Home;

use super::hook::Hook;
use crate::yard::consult::{commands_of, git_commits};
use crate::yard::guard::{self, Judged};

/// The tools whose input names the one file they edit, and the field that names it.
const EDITS: [(&str, &str); 4] = [
    ("Edit", "file_path"),
    ("MultiEdit", "file_path"),
    ("Write", "file_path"),
    ("NotebookEdit", "notebook_path"),
];

/// Claude Code's output for a `PreToolUse` hook: a denial, context or nothing.
pub fn before_tool(hook: &Hook, at: Time) -> Value {
    let Some(judged) = judged(hook, at, |root| tool_action(hook, root)) else {
        return json!({});
    };
    let message = judged.breach.message();
    match judged.response {
        Response::Refuse => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": message,
        }}),
        Response::Tell => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "additionalContext": message,
        }}),
        Response::Record => json!({}),
    }
}

/// Claude Code's output for a `Stop` hook: a main agent's turn kept going once, or nothing.
pub fn before_stop(hook: &Hook, at: Time) -> Value {
    if hook.is_subagent() {
        return json!({});
    }
    let kept_going = hook.raw()["stop_hook_active"].as_bool() == Some(true);
    match judged(hook, at, |_| Some(Action::TurnEnd { kept_going })) {
        Some(judged) if judged.response == Response::Refuse => {
            json!({"decision": "block", "reason": judged.breach.message()})
        }
        _ => json!({}),
    }
}

/// The line that tells an agent, as its session starts, that `loft.guards` holds an unknown
/// value, where it does.
pub fn unknown_level(hook: &Hook) -> Option<String> {
    let (_, root) = guard::open_log(hook.dir())?;
    let (_, unknown) = guard::level(&root);
    unknown.map(|value| {
        format!(
            "`loft.guards` is `{value}`, which is none of `enforce`, `warn` and `record`; the guards act as at `enforce`."
        )
    })
}

/// The breach of the action `action` gives in the hook's tree, posted as a `guard` event.
fn judged(hook: &Hook, at: Time, action: impl FnOnce(&Path) -> Option<Action>) -> Option<Judged> {
    let (log, root) = guard::open_log(hook.dir())?;
    let action = action(&root)?;
    let agent = hook.agent();
    let judged = guard::judge(Home::from_env().as_ref(), &agent, (&log, &root), &action)?;
    crate::yard::post::to_running(&judged.event(&agent, hook.dir(), at));
    Some(judged)
}

/// What the tool call `hook` starts, for the guards: an edit of the file it names, or a commit
/// of the files a `git commit` it runs would hold.
fn tool_action(hook: &Hook, root: &Path) -> Option<Action> {
    let tool = hook.field("tool_name")?;
    let input = &hook.raw()["tool_input"];
    if let Some((_, field)) = EDITS.iter().find(|(name, _)| *name == tool) {
        let path = Path::new(input[*field].as_str()?);
        return Some(Action::Edit(vec![file_at(root, path)]));
    }
    if tool != "Bash" {
        return None;
    }
    let commands = commands_of(input["command"].as_str()?);
    let commit = git_commits(&commands).into_iter().next()?;
    let dir = commit.directory.map_or_else(
        || hook.dir().to_owned(),
        |directory| hook.dir().join(directory),
    );
    let paths = GitCommand::default().committed(&dir, commit.all).ok()?;
    Some(Action::Commit(
        paths.iter().map(|path| File::relative(path)).collect(),
    ))
}

/// The file at `path`, placed against the tree whose top is `root`, both by their real paths:
/// a file not yet written by the real path of its nearest directory that is.
fn file_at(root: &Path, path: &Path) -> File {
    File::at(&real(root), &real(path))
}

/// `path` with its nearest part that exists resolved on disk, and the rest kept as written.
fn real(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(resolved) = base.canonicalize() {
            let rest = path.strip_prefix(base).unwrap_or(Path::new(""));
            return resolved.join(rest);
        }
    }
    path.to_owned()
}

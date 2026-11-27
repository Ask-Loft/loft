//! The guards in Codex's native hooks (the Feature "Guard each mode"): before a tool call that
//! patches files or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once, which the adapter's state
//! remembers by the turn, since Codex does not say that a turn was kept going. Each breach is
//! queued as a `guard` event of the agent.

use std::path::Path;

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::guards::{Action, File, Response};
use yardlog_store::home::Home;

use super::consulted::input_text;
use super::state::State;
use super::translate::{Hook, HookKind};
use crate::yard::consult::{commands_of, git_commits, patched, runs_in};
use crate::yard::guard::{self, Judged};

/// A breach the hook's action makes, with its `guard` event.
pub struct Guarded {
    judged: Judged,
    event: Value,
}

/// The breach of the tool call or the turn's end that `hook` starts, judged before the session's
/// lock is taken, as what a call consults is.
pub fn judge(hook: &Hook) -> Option<Guarded> {
    let agent = hook.agent()?;
    let dir = Path::new(hook.dir());
    let (log, root) = guard::open_log(dir)?;
    let action = match hook.kind() {
        HookKind::PreToolUse => tool_action(hook, &root)?,
        HookKind::Stop if agent.is_main() => Action::TurnEnd { kept_going: false },
        _ => return None,
    };
    let judged = guard::judge(Home::from_env().as_ref(), &agent, (&log, &root), &action)?;
    let at = crate::yard::now().ok()?;
    let event = judged.event(&agent, dir, at);
    Some(Guarded { judged, event })
}

/// Keeps `guarded` under the session's lock: a turn kept going once already goes through, and
/// one kept going now is remembered; gives the breach that stands, with its event queued.
pub fn keep(guarded: Option<Guarded>, hook: &Hook, state: &mut State) -> Option<Guarded> {
    let guarded = guarded?;
    if hook.kind() == HookKind::Stop && guarded.judged.response == Response::Refuse {
        let turn = hook.0["turn_id"].as_str().unwrap_or_default().to_owned();
        if state.kept_turn.as_deref() == Some(turn.as_str()) {
            return None;
        }
        state.kept_turn = Some(turn);
    }
    state.keep(vec![guarded.event.clone()]);
    Some(guarded)
}

/// Codex's output for a breach: a denial, context, a turn kept going, or nothing.
pub fn reply(hook: &Hook, guarded: &Guarded) -> Option<Value> {
    let message = guarded.judged.breach.message();
    match (hook.kind(), guarded.judged.response) {
        (HookKind::PreToolUse, Response::Refuse) => Some(json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": message,
        }})),
        (HookKind::PreToolUse, Response::Tell) => Some(json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "additionalContext": message,
        }})),
        (HookKind::Stop, Response::Refuse) => Some(json!({"decision": "block", "reason": message})),
        _ => None,
    }
}

/// What the tool call `hook` starts, for the guards: a patch of the files it names, or a commit
/// of the files a `git commit` it runs would hold.
fn tool_action(hook: &Hook, root: &Path) -> Option<Action> {
    let text = input_text(&hook.0["tool_input"])?;
    let dir = hook.dir();
    let (edited, patched_in) = match hook.0["tool_name"].as_str()? {
        "apply_patch" => (patched(text), dir.to_owned()),
        "Bash" => {
            let commands = commands_of(text);
            if let Some(at) = runs_in(&commands, dir, "apply_patch") {
                (patched(text), at)
            } else {
                let commit = git_commits(&commands).into_iter().next()?;
                let at = commit
                    .directory
                    .map_or_else(|| Path::new(dir).to_owned(), |sub| Path::new(dir).join(sub));
                let paths = GitCommand::default().committed(&at, commit.all).ok()?;
                return Some(Action::Commit(
                    paths.iter().map(|path| File::relative(path)).collect(),
                ));
            }
        }
        _ => return None,
    };
    let files = edited
        .iter()
        .map(|path| guard::file_at(root, &Path::new(&patched_in).join(path)))
        .collect();
    Some(Action::Edit(files))
}

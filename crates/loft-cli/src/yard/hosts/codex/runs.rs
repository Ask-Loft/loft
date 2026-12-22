//! The runs of an Assembly's declared checks in Codex's native hooks (the Feature "Record an
//! Assembly's checks"): before a shell call that no guard refuses, the start of a run is recorded
//! of each check declared in the agent's working stage that its command runs, and the runs' keys
//! are kept in the session's state by the call; after the call, their end with the exit code Codex
//! gives in `tool_response.exit_code`. A call that ends with none, or whose end no hook hears,
//! leaves the runs with no end: they read as interrupted once the session stops or the Assembly is
//! paused. A shell call of an Assembly that runs no declared check queues a `shell` event that
//! names only the programs it runs.

use std::path::Path;

use serde_json::Value;
use yardlog::Agent;
use yardlog::record::keys::RunKey;
use yardlog::strictness::Response;

use super::state::{Files, State};
use super::translate::{Hook, HookKind};
use crate::yard::commands::assembly::run::{Shell, ended, run_key, started};
use crate::yard::session::event::shell_event;
use crate::yard::session::guard::Judged;

/// The most runs a session's state keeps at once, as it keeps the commits of its shell calls.
const KEPT: usize = 64;

/// Whether `hook` is a shell call's.
fn shell(hook: &Hook) -> bool {
    hook.0["tool_name"] == "Bash"
}

/// What a shell call's start recorded, before the session's lock is taken: the keys of the runs
/// it started, or the `shell` event of one that runs no declared check of an Assembly.
pub enum Begun {
    Runs(Vec<RunKey>),
    Unchecked(Value),
}

/// Records, before the session's lock is taken, the start of the runs the shell call `hook`
/// makes for `agent`, unless the guards refuse it as `guarded` says.
pub fn start(hook: &Hook, agent: Option<&Agent>, guarded: Option<&Judged>) -> Option<Begun> {
    let refused = guarded.is_some_and(|judged| judged.response() == Response::Refuse);
    if hook.kind() != HookKind::PreToolUse || refused || !shell(hook) {
        return None;
    }
    let command = super::consulted::input_text(&hook.0["tool_input"])?;
    let agent = agent?;
    match started(Path::new(hook.dir()), agent, command) {
        Shell::Runs(started) => {
            let keys = started.runs.into_iter().map(|(key, _)| key);
            Some(Begun::Runs(keys.collect()))
        }
        Shell::Unchecked => {
            let at = crate::yard::now().ok()?;
            Some(Begun::Unchecked(shell_event(
                agent,
                hook.dir(),
                command,
                at,
            )))
        }
        Shell::Outside => None,
    }
}

/// Records, before the session's lock is taken, the end of the runs the shell call `hook` ends
/// for `agent`, where the session's state keeps any for the call and Codex gives its exit code.
pub fn end(hook: &Hook, agent: Option<&Agent>, files: &Files) {
    if hook.kind() != HookKind::PostToolUse || !shell(hook) {
        return;
    }
    let Some(call) = hook.0["tool_use_id"].as_str() else {
        return;
    };
    let exit = hook.0["tool_response"]["exit_code"].as_i64();
    let (Some(agent), Some(exit)) = (agent, exit) else {
        return;
    };
    let keys = files.peek(|state| {
        (state.runs.iter())
            .filter(|(kept, _)| kept == call)
            .filter_map(|(_, run)| run_key(run))
            .collect::<Vec<_>>()
    });
    ended(
        Path::new(hook.dir()),
        agent,
        &keys.unwrap_or_default(),
        exit,
    );
}

/// Keeps, under the session's lock, the runs a shell call `begun` started, or queues the `shell`
/// event of one that runs no declared check; forgets the runs as the call ends.
pub fn keep(hook: &Hook, state: &mut State, begun: Option<Begun>) {
    if let Some(Begun::Unchecked(event)) = begun {
        state.keep(vec![event]);
        return;
    }
    let Some(call) = hook.0["tool_use_id"].as_str() else {
        return;
    };
    match (hook.kind(), begun) {
        (HookKind::PreToolUse, Some(Begun::Runs(runs))) => {
            state.runs.retain(|(kept, _)| kept != call);
            let runs = runs.iter().map(|run| (call.to_owned(), run.to_string()));
            state.runs.extend(runs);
            let over = state.runs.len().saturating_sub(KEPT);
            state.runs.drain(..over);
        }
        (HookKind::PostToolUse, _) => state.runs.retain(|(kept, _)| kept != call),
        _ => {}
    }
}

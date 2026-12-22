//! The guards in Codex's native hooks (the Feature "Guard each mode"): before a tool call that
//! patches files or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once, which the adapter's state
//! remembers by the turn, since Codex does not say that a turn was kept going. Each breach is
//! queued as a `guard` event of the agent. Before a shell call that runs no commit the guard
//! reads whole, the commit checked out is kept in the session's state by the call, and after it
//! a commit made since that holds `spec/` and other files is recorded.

use std::path::Path;

use serde_json::Value;
use yardlog::Agent;
use yardlog::strictness::Response;

use super::consulted::Call as Parsed;
use super::state::{Files, State};
use super::translate::{Hook, HookKind, refused_end};
use crate::yard::now;
use crate::yard::session::consult::git_commit;
use crate::yard::session::guard::{self, Before, Call, Judged, Watched};

/// The most breaches told at a turn's end that a session's state keeps for the next prompt.
const TOLD: usize = 8;

/// The most shell calls whose commit a session's state keeps at once.
const WATCHED: usize = 64;

/// The agent the hook's call belongs to, as the session's state names it, read before the
/// session's lock is taken: none where the hook is ambiguous, as a tool hook that names no agent
/// while subagents run is.
pub fn agent(hook: &Hook, files: &Files) -> Option<Agent> {
    files
        .peek(|state| hook.caller(&state).map(|caller| caller.agent()))
        .ok()
        .flatten()
}

/// The breach of the tool call `parsed`, or of the main agent's turn's end, that `hook` starts
/// for `agent`, judged before the session's lock is taken, as what a call consults is; and for a
/// shell call that no breach stops or tells of, the commit checked out.
pub fn judge(
    hook: &Hook,
    agent: Option<&Agent>,
    parsed: Option<&Parsed>,
) -> (Option<Judged>, Option<Before>) {
    let Some(agent) = agent else {
        return (None, None);
    };
    let (call, watched) = match (hook.kind(), parsed) {
        (HookKind::PreToolUse, Some(parsed)) => tool_call(parsed),
        // A call of a tool that runs no shell command and patches no file is held only by a pause.
        (HookKind::PreToolUse, None) => (Some(Call::Tool), None),
        (HookKind::Stop, _) if agent.is_main() => (Some(Call::TurnEnd { kept_going: false }), None),
        _ => (None, None),
    };
    let judged = call.and_then(|call| guard::judge_call(agent, Path::new(hook.dir()), call));
    let before = watched.and_then(|watched| guard::before(judged.as_ref(), &watched));
    (judged, before)
}

/// The breaches of the commits a watched shell call of `agent` made, where `hook` ends one, read
/// before the session's lock is taken.
pub fn made(hook: &Hook, agent: Option<&Agent>, files: &Files) -> Vec<Judged> {
    let watched = hook.kind() == HookKind::PostToolUse && hook.0["tool_name"] == "Bash";
    let (Some(call), Some(agent), true) = (hook.0["tool_use_id"].as_str(), agent, watched) else {
        return Vec::new();
    };
    files
        .peek(|state| {
            state
                .heads
                .iter()
                .find(|(kept, _)| kept == call)
                .map(|(_, before)| before.clone())
        })
        .ok()
        .flatten()
        .map_or_else(Vec::new, |before| guard::after(agent, &before))
}

/// Queues, under the session's lock, the events of the commits a watched shell call of `agent`
/// made.
pub fn keep_made(made: &[Judged], hook: &Hook, agent: Option<&Agent>, state: &mut State) {
    if let (Some(agent), Ok(at)) = (agent, now()) {
        let dir = Path::new(hook.dir());
        state.keep(
            made.iter()
                .map(|judged| judged.event(agent, dir, at))
                .collect(),
        );
    }
}

/// Keeps, under the session's lock, the commit checked out before a watched shell call, and
/// forgets it as the call ends.
pub fn watch(hook: &Hook, state: &mut State, before: Option<Before>) {
    let Some(call) = hook.0["tool_use_id"].as_str() else {
        return;
    };
    match (hook.kind(), before) {
        (HookKind::PreToolUse, Some(before)) => {
            state.heads.retain(|(kept, _)| kept != call);
            state.heads.push((call.to_owned(), before));
            let over = state.heads.len().saturating_sub(WATCHED);
            state.heads.drain(..over);
        }
        (HookKind::PostToolUse, _) => state.heads.retain(|(kept, _)| kept != call),
        _ => {}
    }
}

/// Consume a stop refusal before translating the hook. A repeated refusal
/// for the same turn falls through to the ordinary turn end.
pub fn blocked_stop(
    judged: &mut Option<Judged>,
    hook: &Hook,
    agent: Option<&Agent>,
    state: &mut State,
) -> Option<Judged> {
    if hook.kind() == HookKind::Stop && judged.as_ref()?.response() == Response::Refuse {
        keep(judged.take(), hook, agent, state)
    } else {
        None
    }
}

/// Keeps `judged` under the session's lock: a turn kept going once already goes through, and
/// one kept going now is remembered; gives the breach that stands, with its event queued, and
/// for a tool call refused, the call's failed end.
pub fn keep(
    judged: Option<Judged>,
    hook: &Hook,
    agent: Option<&Agent>,
    state: &mut State,
) -> Option<Judged> {
    let judged = judged?;
    let refused = judged.response() == Response::Refuse;
    if hook.kind() == HookKind::Stop && judged.response() == Response::Tell {
        state.told.push(judged.breach.message());
        let over = state.told.len().saturating_sub(TOLD);
        state.told.drain(..over);
    }
    if hook.kind() == HookKind::Stop && refused {
        let turn = hook.0["turn_id"].as_str().unwrap_or_default().to_owned();
        if state.kept_turn.as_deref() == Some(turn.as_str()) {
            return None;
        }
        state.kept_turn = Some(turn);
    }
    if let (Some(agent), Ok(at)) = (agent, now()) {
        let mut events = vec![judged.event(agent, Path::new(hook.dir()), at)];
        if hook.kind() == HookKind::PreToolUse && refused {
            events.extend(refused_end(hook, state, &at.to_string()));
        }
        state.keep(events);
    }
    Some(judged)
}

/// Codex's output for a breach: a denial, context, a turn kept going, the host's message as a
/// turn ends, which is the one field of Codex's `Stop` output that carries words without keeping
/// the turn going and which Codex shows the person as a warning, or nothing. The model hears a
/// breach told at a turn's end with the next prompt's context.
pub fn reply(hook: &Hook, judged: &Judged) -> Option<Value> {
    match (hook.kind(), judged.response()) {
        (HookKind::PreToolUse, _) => judged.before_tool(),
        (HookKind::Stop, Response::Tell) => {
            Some(serde_json::json!({"systemMessage": judged.breach.message()}))
        }
        (HookKind::Stop, _) => judged.before_stop(),
        _ => None,
    }
}

/// What the tool call `parsed` starts, for the guards: a patch of the files it names, a
/// `git commit` it runs, or any other shell call but one that only reads Yard Log or resumes the
/// Assembly; and for a shell call, the directory to watch.
fn tool_call(parsed: &Parsed) -> (Option<Call>, Option<Watched>) {
    if !parsed.edited.is_empty() {
        let at = Path::new(&parsed.patched_in);
        let edit = Call::Edit(parsed.edited.iter().map(|path| at.join(path)).collect());
        return (Some(edit), None);
    }
    let commit = git_commit(&parsed.commands, &parsed.dir);
    let (call, watched) = guard::shell_call(commit, &parsed.commands, Path::new(&parsed.dir));
    (call, Some(watched))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{State, WATCHED, watch};
    use crate::yard::hosts::codex::translate::Hook;
    use crate::yard::session::guard::Before;

    fn starting(call: &str) -> Hook {
        let hook = json!({"session_id": "s", "cwd": "/w", "hook_event_name": "PreToolUse",
            "turn_id": "t", "tool_name": "Bash", "tool_use_id": call});
        Hook::read(hook).unwrap()
    }

    fn kept() -> Before {
        Before {
            dir: "/w".to_owned(),
            born: true,
            mark: None,
            told_first: false,
            concludes: false,
        }
    }

    #[test]
    fn a_full_watch_list_forgets_its_oldest_call_whatever_the_calls_are_named() {
        let mut state = State::default();
        for at in 0..WATCHED {
            watch(
                &starting(&format!("call-{at:03}")),
                &mut state,
                Some(kept()),
            );
        }
        watch(&starting("aaa-newest"), &mut state, Some(kept()));
        let calls: Vec<&str> = state.heads.iter().map(|(call, _)| call.as_str()).collect();
        assert_eq!(calls.len(), WATCHED);
        assert_eq!(calls.first(), Some(&"call-001"), "the oldest call went");
        assert_eq!(calls.last(), Some(&"aaa-newest"), "the newest call stays");
    }
}

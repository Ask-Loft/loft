//! The guards in Codex's native hooks (the Feature "Guard each mode"): before a tool call that
//! patches files or runs `git commit`, a breach is a denial with its reason at `enforce`, the
//! hook's context at `warn`, and nothing at `record`; as a main agent's turn would end in `spec`
//! without the spec gate's approval, the turn is kept going once, which the adapter's state
//! remembers by the turn, since Codex does not say that a turn was kept going. Each breach is
//! queued as a `guard` event of the agent.

use std::path::Path;

use serde_json::Value;
use yardlog::guards::Response;

use super::consulted::Call as Parsed;
use super::state::State;
use super::translate::{Hook, HookKind, refused_end};
use crate::yard::consult::git_commit;
use crate::yard::guard::{self, Call, Judged};

/// The breach of the tool call `parsed`, or of the main agent's turn's end, that `hook` starts,
/// judged before the session's lock is taken, as what a call consults is.
pub fn judge(hook: &Hook, parsed: Option<&Parsed>) -> Option<Judged> {
    let agent = hook.agent()?;
    let call = match hook.kind() {
        HookKind::PreToolUse => tool_call(parsed?)?,
        HookKind::Stop if agent.is_main() => Call::TurnEnd { kept_going: false },
        _ => return None,
    };
    guard::judge_call(&agent, Path::new(hook.dir()), call)
}

/// Keeps `judged` under the session's lock: a turn kept going once already goes through, and
/// one kept going now is remembered; gives the breach that stands, with its event queued, and
/// for a tool call refused, the call's failed end.
pub fn keep(judged: Option<Judged>, hook: &Hook, state: &mut State) -> Option<Judged> {
    let judged = judged?;
    let refused = judged.response() == Response::Refuse;
    if hook.kind() == HookKind::Stop && refused {
        let turn = hook.0["turn_id"].as_str().unwrap_or_default().to_owned();
        if state.kept_turn.as_deref() == Some(turn.as_str()) {
            return None;
        }
        state.kept_turn = Some(turn);
    }
    if let (Some(agent), Ok(at)) = (hook.agent(), crate::yard::now()) {
        let mut events = vec![judged.event(&agent, Path::new(hook.dir()), at)];
        if hook.kind() == HookKind::PreToolUse && refused {
            events.extend(refused_end(hook, state, &at.to_string()));
        }
        state.keep(events);
    }
    Some(judged)
}

/// Codex's output for a breach: a denial, context, a turn kept going, or nothing.
pub fn reply(hook: &Hook, judged: &Judged) -> Option<Value> {
    match hook.kind() {
        HookKind::PreToolUse => judged.before_tool(),
        HookKind::Stop => judged.before_stop(),
        _ => None,
    }
}

/// What the tool call `parsed` starts, for the guards: a patch of the files it names, or a
/// `git commit` it runs.
fn tool_call(parsed: &Parsed) -> Option<Call> {
    if !parsed.edited.is_empty() {
        let at = Path::new(&parsed.patched_in);
        return Some(Call::Edit(
            parsed.edited.iter().map(|path| at.join(path)).collect(),
        ));
    }
    git_commit(&parsed.commands, &parsed.dir).map(Call::Commit)
}

//! The end of an agent's plan mode that the person's approval makes (the Feature "Keep each
//! agent's mode"): the approval of a plan an agent presented, a session's main agent or a
//! subagent, in its host's plan mode or not, moves that agent from `plan` to `build` by an event
//! of its own, `plan.approved`, made by the person and kept in its session's event log like every
//! other; the host's own `plan.end` stays the host's word on its plan mode. A host
//! that ends `ExitPlanMode` itself, or Codex, whose plan mode the page cannot change, may go on
//! reporting the mode `plan` after the approval.

use std::path::Path;

use serde_json::Value;
use yardlog::assembly::gates::returned_since;
use yardlog::log::Given;
use yardlog::query::{self, State};
use yardlog::record::body::Verdict;
use yardlog::write::respond::{Answered, Reply};
use yardlog::{Agent, BlockKey, Time, YardLog};

use crate::yard::caller::Continuations;
use crate::yard::session::event::agent_event;

/// The `plan.approved` event, at `at`, of each agent that presented a plan that `replies` approved
/// and `answered` recorded, and, for a session's main agent, of the latest session that
/// `continuations` record as continuing it, in the tree `tree`: none for a plan decided
/// elsewhere first or rejected, or approved together with answers whose return unpassed the
/// gate it serves, which reads as a rejection.
pub fn events(
    log: &YardLog,
    (replies, answered): (&[Reply], &Answered),
    continuations: Option<&Continuations>,
    at: Time,
    tree: &Path,
) -> Vec<Value> {
    let dir = tree.display().to_string();
    replies
        .iter()
        .filter(|reply| {
            let approved = matches!(&reply.given, Given::Outcome { verdict, .. } if *verdict == Verdict::Approved);
            approved && answered.recorded.contains(&reply.block) && !returned(log, reply.block)
        })
        .filter_map(|reply| presenter(log, reply.block))
        .flat_map(|agent| {
            let latest = continuations
                .filter(|_| agent.is_main())
                .and_then(|known| latest(known, agent))
                .map(|session| Agent::main_in(&agent.host, &session));
            std::iter::once(agent.clone()).chain(latest).map(|agent| {
                let mut event = agent_event(&agent, &dir, "plan.approved", at);
                event["by"] = "person".into();
                event
            })
        })
        .collect()
}

/// Whether a return made since the person's answer to `block` that counts unpassed the gate the
/// block serves.
fn returned(log: &YardLog, block: BlockKey) -> bool {
    log.block(block).is_some_and(|(_, block)| {
        query::counted(log, block).is_some_and(|response| returned_since(log, block, response))
    })
}

/// The latest session that continues `agent`'s, where one does: the end of its chain of
/// continuations, which a chain that comes back on itself ends where it would repeat.
fn latest(continuations: &Continuations, agent: &Agent) -> Option<String> {
    let mut seen = vec![agent.session.clone()];
    while let Some(next) = continuations.continued_by(&agent.host, seen.last()?) {
        if seen.contains(&next) {
            break;
        }
        seen.push(next);
    }
    seen.pop().filter(|last| *last != agent.session)
}

/// The agent that sent the latest submission of `block` not withdrawn, where an agent sent it.
fn presenter(log: &YardLog, block: BlockKey) -> Option<&Agent> {
    log.root
        .submissions
        .iter()
        .filter(|submission| submission.blocks.contains(&block))
        .filter(|submission| query::state_of(log, submission) != State::Withdrawn)
        .max_by_key(|submission| {
            let sent = query::sending(submission);
            (sent.at, sent.revision)
        })
        .and_then(|submission| query::sender(submission).agent())
}

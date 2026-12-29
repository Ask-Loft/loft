//! A session heard on an Assembly again (the Feature "Stop and resume an Assembly"): where an
//! agent's command finds the Assembly paused by an interruption, it records, before it acts, that
//! the interruption ended as the agent carried on, with the model the agent's session's events
//! last gave for it.

use yardlog::assembly::standing::standing;
use yardlog::write::pause::Gap;
use yardlog::{Agent, Time, YardLog};
use yardlog_store::Held;
use yardlog_store::home::Home;

use crate::yard::branch::{Branch, Unapplied, log_of};
use crate::yard::failure::Failure;
use crate::yard::page::sessions::{Heard, stopped};

/// The model `agent`'s session's events last gave for it, as this machine keeps them.
pub fn model_of(agent: &Agent) -> Option<String> {
    let home = Home::from_env()?;
    super::totals::last_model(&home, agent)
}

/// Records, where `agent` is heard on an Assembly at `at` and finds it paused by an interruption,
/// that the interruption ended as `agent` carried on, and gives Yard Log as it then is; else gives
/// `held` as it is. One whose base branch holds it is shipped, so nothing interrupted it.
pub fn carry_on(branch: &Branch, held: Held, agent: &Agent, at: Time) -> Result<Held, Failure> {
    let Some(since) = log_of(&held).and_then(|log| gap(log, agent, at)) else {
        return Ok(held);
    };
    if branch.merged(&held)? {
        return Ok(held);
    }
    let facts = branch.facts(log_of(&held), model_of(agent))?;
    let gap = Gap {
        since,
        at,
        agent: agent.clone(),
    };
    // Yard Log removed or closed since it was read takes no interruption.
    let _gone = branch.update(|current| match current {
        Some(mut log) if !log.is_closed() => {
            yardlog::write::pause::carried_on(&mut log, &gap, &facts);
            Ok((log, ()))
        }
        _ => Err(Unapplied::Refused(())),
    })?;
    Ok(branch.store.read()?)
}

/// When the interruption `agent` ends, carrying on at `at` with the Assembly whose Yard Log is
/// `log`, started: where the Assembly is at work and every agent of it went unheard since an
/// agent last changed it, `agent`'s own session among them. A session that is still heard, as one
/// that slept and woke is, cannot tell a gap from its own beat, so it records none; and an
/// interruption recorded is a change, so it is never recorded twice. Closed Yard Log takes no more
/// writes, so no session carries on with it.
fn gap(log: &YardLog, agent: &Agent, at: Time) -> Option<Time> {
    if log.is_closed() {
        return None;
    }
    let sessions = Heard::read(&Home::from_env()?);
    let standing = standing(log, false)?;
    let heard = sessions.agents(standing.sessions.iter().copied());
    let since = standing.heard(&heard, at).interrupted?;
    let own = sessions.agents(std::iter::once(agent));
    own.into_iter()
        .all(|last| stopped(last, at))
        .then_some(since)
}

//! The Yard translator (the Feature "Translate host observations"): the one way from what a
//! host's hook reports to Yard's activity and the guards' judgments. A [`Provider`] decodes its
//! host's hook into an [`Observation`], keeps the session's [`Activity`] and encodes the answer;
//! the rules between the two are here, the same for every provider, and know no host by name.
//!
//! A hook takes two steps, since a fact may be asked of git and an adapter keeps its state under
//! a lock: [`prepare`] reads the facts and judges the call before the lock is taken, and
//! [`Prepared::translate`] turns them into events under it. The queue of those events, their
//! delivery, the collection of usage and the host's own controls stay with the adapter.

mod activity;
mod consulted;
mod judgment;
mod observation;
mod provider;
#[cfg(test)]
mod tests;

pub use activity::Activity;
pub use judgment::{Prepared, Translated, prepare};
pub use observation::{Actor, Edit, Ended, Invalid, Moment, Observation, Read, Scene, Tool, Work};
pub use provider::{Counters, Provider, event};

use std::path::Path;

use yardlog::Agent;

use crate::yard::args::Runner;
use crate::yard::commands::read::briefing_of;
use crate::yard::failure::Failure;

/// The briefing of `agent` as it starts in `dir`, which records the read it shows as the
/// agent's last: the context every host gives its agent, before the host's own words.
pub fn briefing(agent: &Agent, dir: &str, port: u16) -> Result<String, Failure> {
    let runner = Runner {
        host: agent.host.clone(),
        session: Some(agent.session.clone()),
        agent: agent.subagent.as_ref().map(|sub| sub.id.clone()),
        agent_type: agent.subagent.as_ref().map(|sub| sub.kind.clone()),
        tree: None,
    };
    let read = briefing_of(Path::new(dir), runner, port)?;
    let text = read["context"]["text"].as_str().unwrap_or_default();
    Ok(text.to_owned())
}

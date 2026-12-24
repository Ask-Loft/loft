//! The Yard translator (the Feature "Translate host observations"): the one way from what a
//! host's hook reports to Yard's activity and the guards' judgments. A [`Provider`] decodes its
//! host's hook into an [`Observation`], keeps the session's [`Activity`] and encodes the answer;
//! the rules between the two are here, the same for every provider, and know no host by name.
//!
//! A hook takes two steps, since a fact may be asked of git and an adapter keeps its state under
//! a lock: [`prepare`] reads the facts and judges the call before the lock is taken, and
//! [`Prepared::translate`] turns them into events under it. The queue of those events, their
//! delivery, the collection of usage and the host's own controls stay with the adapter.

mod acting;
mod activity;
mod consulted;
mod delegated;
mod exit;
mod happened;
mod judgment;
mod observation;
mod provider;
mod runs;
#[cfg(test)]
mod tests;

pub use acting::acts_for_another;
pub use activity::{Activity, WATCHED};
pub use exit::Code;
pub use judgment::{Prepared, Translated, judge, prepare};
pub use observation::{
    Actor, Ended, Files, Group, Invalid, Moment, Observation, Requested, Scene, Service, Tool, Work,
};
pub use provider::{CallIds, Counters, Provider, event};
pub use runs::{Keep, Started};

use std::path::Path;

use yardlog::Agent;

use crate::yard::args::Runner;
pub use crate::yard::caller::delegates::Launch;
use crate::yard::commands::read::briefing_of;
use crate::yard::failure::Failure;
pub use crate::yard::session::guard::Judged;
pub use crate::yard::session::request::waiting;
pub use crate::yard::session::uses_loft::Acts;
pub use crate::yard::working_tree::is_top;

/// The briefing of `agent` as it starts in `dir`, which records the read it shows as the
/// agent's last: the context every host gives its agent, before the host's own words.
pub fn briefing(agent: &Agent, dir: &str, port: u16) -> Result<String, Failure> {
    let read = briefing_of(Path::new(dir), Runner::from(agent), port)?;
    let text = read["context"]["text"].as_str().unwrap_or_default();
    Ok(text.to_owned())
}

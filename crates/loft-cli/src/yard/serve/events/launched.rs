//! The sessions among a batch's whose main agent is a T3 delegate, by the links the machine keeps
//! as the batch arrives.

use yardlog::{Agent, Delegate};
use yardlog_store::home::Home;

use super::arrival::{AgentAt, Launchers};
use crate::yard::caller::Continuations;
use crate::yard::session::event::{Event, Who};

/// The longest chain of launchers followed, against a cycle in a file edited by hand.
const LONGEST_CHAIN: usize = 64;

/// What the machine records of its sessions, none where it cannot be read.
pub(super) struct Links(Option<Continuations>);

impl Links {
    pub(super) fn of(home: &Home) -> Self {
        Self(Continuations::read(Some(home)).ok())
    }

    /// The launchers up the chain of each of `events`' sessions that has one.
    pub(super) fn launchers(&self, events: &[Event]) -> Launchers {
        let mut launchers = Launchers::new();
        for event in events {
            let of = || self.chain(&event.agent());
            launchers.entry(event.session_key()).or_insert_with(of);
        }
        launchers.retain(|_, chain| !chain.is_empty());
        launchers
    }

    /// What is known of the launch of `agent`'s session's main agent, where that is a T3 delegate.
    pub(super) fn delegate(&self, agent: &Agent) -> Option<&Delegate> {
        self.0.as_ref()?.delegate(agent)
    }

    /// The launchers up the chain of `agent`'s session, the nearest first.
    fn chain(&self, agent: &Agent) -> Vec<AgentAt> {
        let next = |agent: &&Agent| self.delegate(agent)?.launcher.as_ref();
        let first = self
            .delegate(agent)
            .and_then(|known| known.launcher.as_ref());
        std::iter::successors(first, next)
            .take(LONGEST_CHAIN)
            .map(at)
            .collect()
    }
}

/// `agent` as the page server keeps its events.
fn at(agent: &Agent) -> AgentAt {
    let who = agent.subagent.as_ref().map_or(Who::Main, |sub| Who::Sub {
        id: sub.id.clone(),
        kind: sub.kind.clone(),
    });
    let session = yardlog::actor::identity::session_key(&agent.host, &agent.session);
    (session, who)
}

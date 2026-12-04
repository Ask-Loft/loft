//! Where an Assembly stands, as a read derives it from its Yard Log: its station, the station
//! of its current cycle; its state; and the answers it waits on. Whether its base branch holds
//! its Yard Log is git's to know, so the caller says; when each of its agents' sessions was last
//! heard is the machine's to know, so the caller says that too, and an Assembly at work whose
//! agents all went unheard for [`UNHEARD`] seconds reads as paused by an interruption.

use std::collections::BTreeMap;

use crate::actor::act::{Actor, Agent, Time};
use crate::log::YardLog;
use crate::query;
use crate::record::assembly::{Assembly, Cycle};
use crate::record::line::StationId;

/// How many seconds every agent of an Assembly at work goes unheard before it reads as paused
/// by an interruption.
pub const UNHEARD: u64 = 60;

/// An Assembly's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    AtWork,
    WaitsOnYou,
    Paused,
    Shipped,
    Dropped,
}

impl State {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AtWork => "at work",
            Self::WaitsOnYou => "waits on you",
            Self::Paused => "paused",
            Self::Shipped => "shipped",
            Self::Dropped => "dropped",
        }
    }
}

/// What a read of an Assembly gives of where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing<'a> {
    pub assembly: &'a Assembly,
    /// The station of its current cycle; none once it is shipped.
    pub station: Option<&'a StationId>,
    pub cycle: Option<&'a Cycle>,
    pub state: State,
    /// The blocks of its station's open submissions that wait on the person.
    pub waiting: usize,
    /// Its agents: one for each session whose Acts its Yard Log holds, a subagent through its
    /// session, in the order of their host and session.
    pub sessions: Vec<&'a Agent>,
    /// When an agent last changed its Yard Log: the latest of the Acts by an agent it holds.
    pub acted: Option<Time>,
    /// When the interruption it reads as paused by started: when the last of its agents was
    /// last heard. None unless [`Standing::heard`] found one.
    pub interrupted: Option<Time>,
}

impl Standing<'_> {
    /// The standing as it reads with its agents' sessions last heard at `heard`, by `now`: an
    /// Assembly at work whose agents all went unheard for [`UNHEARD`] seconds reads as paused by
    /// an interruption since the last of them was heard. Where none of them was ever heard, no
    /// interruption has a start, and it reads as it stands.
    #[must_use]
    pub fn heard(mut self, heard: &[Option<Time>], now: Time) -> Self {
        if self.state == State::AtWork
            && let Some(since) = Self::interruption(heard, self.acted, now)
        {
            self.state = State::Paused;
            self.interrupted = Some(since);
        }
        self
    }

    /// When the interruption of an Assembly at work started, whose agents' sessions were last
    /// heard at `heard` and whose Yard Log an agent last changed at `acted`: the later of the two,
    /// where [`UNHEARD`] seconds passed since it by `now`; none where they did not, or no session
    /// was ever heard. An agent that changes Yard Log is heard by that change, so an interruption
    /// once recorded starts again only after the agent that recorded it. A caller that keeps the
    /// sessions and the last change apart from Yard Log, as the page server's list does, reads it
    /// here.
    #[must_use]
    pub fn interruption(heard: &[Option<Time>], acted: Option<Time>, now: Time) -> Option<Time> {
        let last = heard.iter().flatten().max().copied()?;
        let since = acted.map_or(last, |acted| acted.max(last));
        (now.unix_seconds().saturating_sub(since.unix_seconds()) >= UNHEARD).then_some(since)
    }
}

/// Each Act by an agent that the Yard Log `log` holds, with that agent.
fn agent_acts(log: &YardLog) -> impl Iterator<Item = (&Agent, Time)> {
    let acts = log.root.acts.iter().chain(&log.root.arriving);
    acts.chain(std::iter::once(&log.root.opened))
        .filter_map(|act| match &act.actor {
            Actor::Agent(agent) => Some((agent, act.at)),
            Actor::Person { .. } => None,
        })
}

/// The agents of the Assembly whose Yard Log is `log`, one for each session whose Acts it holds,
/// in the order of their host and session.
fn sessions(log: &YardLog) -> Vec<&Agent> {
    let mut found: BTreeMap<(&str, &str), &Agent> = BTreeMap::new();
    for (agent, _) in agent_acts(log) {
        found
            .entry((agent.host.as_str(), agent.session.as_str()))
            .or_insert(agent);
    }
    found.into_values().collect()
}

/// Where the Assembly whose Yard Log is `log` stands, or none for a plain Yard Log.
/// `on_base` says whether its base branch holds its Yard Log.
#[must_use]
pub fn standing(log: &YardLog, on_base: bool) -> Option<Standing<'_>> {
    let assembly = log.assembly()?;
    let cycle = assembly.current();
    let shipped = assembly.dropped.is_none() && (assembly.merged.is_some() || on_base);
    let station = cycle.map(|cycle| &cycle.station).filter(|_| !shipped);
    let waiting = station.map_or(0, |station| waiting_at(log, station));
    let paused = assembly.open_pause().is_some();
    let state = if assembly.dropped.is_some() {
        State::Dropped
    } else if shipped {
        State::Shipped
    } else if paused {
        State::Paused
    } else if waiting > 0 {
        State::WaitsOnYou
    } else {
        State::AtWork
    };
    Some(Standing {
        assembly,
        station,
        cycle,
        state,
        waiting,
        sessions: sessions(log),
        acted: agent_acts(log).map(|(_, at)| at).max(),
        interrupted: None,
    })
}

/// The blocks of the open submissions of `station`'s stages that the person has not answered
/// or decided.
fn waiting_at(log: &YardLog, station: &StationId) -> usize {
    query::open_submissions(log)
        .into_iter()
        .filter_map(|key| log.submission(key))
        .flat_map(|submission| submission.blocks.iter().copied())
        .filter(|key| log.station_of(*key) == Some(station))
        .filter_map(|key| log.block(key).map(|(_, block)| block))
        .filter(|block| query::counted(log, block).is_none())
        .count()
}

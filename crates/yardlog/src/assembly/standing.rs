//! Where an Assembly stands, as a read derives it from its Yard Log: its station, the station
//! of its current cycle; its state; and the answers it waits on. Whether its base branch holds
//! its Yard Log is git's to know, so the caller says; when each of its agents' sessions was last
//! heard is the machine's to know, so the caller says that too, and an Assembly at work whose
//! agents all went unheard for [`UNHEARD`] seconds reads as paused by an interruption.

use std::collections::BTreeMap;

use crate::actor::act::{Actor, Agent, Time};
use crate::log::{Happened, Root, YardLog};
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
    /// The blocks of its open submissions that wait on the person; none once it is shipped.
    pub waiting: usize,
    /// Its agents: one for each session whose Acts its Yard Log holds, a subagent through its
    /// session, in the order of their host and session.
    pub sessions: Vec<&'a Agent>,
    /// When an agent last changed its Yard Log: the latest of the Acts by an agent it holds.
    pub acted: Option<Time>,
    /// When the person last answered a submission of it.
    pub answered: Option<Time>,
    /// When the interruption it reads as paused by started: when the last of its agents was
    /// last heard, or the person's last answer where that came later. None unless
    /// [`Standing::heard`] found one.
    pub interrupted: Option<Time>,
}

impl Standing<'_> {
    /// The standing as it reads with its agents' sessions last heard at `heard`, by `now`: an
    /// Assembly at work whose agents all went unheard for [`UNHEARD`] seconds reads as paused by
    /// an interruption ([`Standing::interruption`]). Where none of them was ever heard, no
    /// interruption has a start, and it reads as it stands.
    #[must_use]
    pub fn heard(mut self, heard: &[Option<Time>], now: Time) -> Self {
        if self.state == State::AtWork
            && let Some(since) = Self::interruption(heard, self.acted, self.answered, now)
        {
            self.state = State::Paused;
            self.interrupted = Some(since);
        }
        self
    }

    /// When the interruption of an Assembly at work started, whose agents' sessions were last
    /// heard at `heard`, whose Yard Log an agent last changed at `acted` and whose person last
    /// answered at `answered`. Its agents went unheard since the later of the first two, and where
    /// [`UNHEARD`] seconds passed since that by `now`, the interruption started then, or at the
    /// answer where that came later, since the Assembly waited on the person until then; none where
    /// they did not, or no session was ever heard. An agent that changes Yard Log is heard by that
    /// change, so an interruption once recorded starts again only after the agent that recorded
    /// it. A caller that keeps these times apart from Yard Log, as the page server's list does,
    /// reads it here.
    #[must_use]
    pub fn interruption(
        heard: &[Option<Time>],
        acted: Option<Time>,
        answered: Option<Time>,
        now: Time,
    ) -> Option<Time> {
        let last = heard.iter().flatten().max().copied()?;
        let unheard = acted.map_or(last, |acted| acted.max(last));
        (now.unix_seconds().saturating_sub(unheard.unix_seconds()) >= UNHEARD)
            .then(|| answered.map_or(unheard, |answered| answered.max(unheard)))
    }
}

/// Each Act by an agent that the Yard Log whose root is `root` holds, with that agent.
pub(super) fn agent_acts(root: &Root) -> impl Iterator<Item = (&Agent, Time)> {
    let acts = root.acts.iter().chain(&root.arriving);
    acts.chain(std::iter::once(&root.opened))
        .filter_map(|act| match &act.actor {
            Actor::Agent(agent) => Some((agent, act.at)),
            Actor::Person { .. } => None,
        })
}

/// The agents that wrote the Yard Log whose root is `root`, one for each session whose Acts it
/// holds, in the order of their host and session.
#[must_use]
pub fn sessions(root: &Root) -> Vec<&Agent> {
    let mut found: BTreeMap<(&str, &str), &Agent> = BTreeMap::new();
    for (agent, _) in agent_acts(root) {
        found
            .entry((agent.host.as_str(), agent.session.as_str()))
            .or_insert(agent);
    }
    found.into_values().collect()
}

/// When an agent last wrote the Yard Log whose root is `root`, where one ever did.
#[must_use]
pub fn acted(root: &Root) -> Option<Time> {
    agent_acts(root).map(|(_, at)| at).max()
}

/// When the person answered each submission of the Yard Log whose root is `root` that they did.
pub(super) fn answers(root: &Root) -> impl Iterator<Item = Time> {
    (root.submissions.iter())
        .flat_map(|submission| &submission.changes)
        .filter(|change| change.what == Happened::Answered)
        .map(|change| change.act.at)
}

/// When the person last answered a submission of the Yard Log whose root is `root`, where they
/// ever did.
#[must_use]
pub fn answered(root: &Root) -> Option<Time> {
    answers(root).max()
}

/// Where the Assembly whose Yard Log is `log` stands, or none for a plain Yard Log.
/// `on_base` says whether its base branch holds its Yard Log.
#[must_use]
pub fn standing(log: &YardLog, on_base: bool) -> Option<Standing<'_>> {
    let assembly = log.assembly()?;
    let cycle = assembly.current();
    let shipped = assembly.dropped.is_none() && (assembly.merged.is_some() || on_base);
    let station = cycle.map(|cycle| &cycle.station).filter(|_| !shipped);
    // The ship request, a block of Ship, is sent while the Assembly is at QA: whichever station's
    // stage holds a block that waits, the Assembly waits.
    let waiting = station.map_or(0, |_| query::waiting(log).len());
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
        sessions: sessions(&log.root),
        acted: acted(&log.root),
        answered: answered(&log.root),
        interrupted: None,
    })
}

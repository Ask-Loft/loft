//! When an Assembly's agents were heard, as the machine tells it, and the interruption its merge
//! ended (the Feature "Stop and resume an Assembly"). A merge may be recorded long after it was
//! made, once agents were heard again, so what stood by the merge is read here: which sessions had
//! worked on the Assembly, when each had last been heard and what the person had answered. What
//! came after the merge counts for nothing.

use std::collections::{BTreeMap, BTreeSet};

use super::figures;
use super::standing::{Standing, UNHEARD, agent_acts, answers};
use crate::actor::act::Time;
use crate::actor::identity::session_key;
use crate::log::YardLog;

/// When one session was heard on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub last: Time,
    /// Each stretch of [`UNHEARD`] seconds or more for which it went unheard and was then heard
    /// again: when it was last heard before, and when it was heard again.
    pub silences: Vec<(Time, Time)>,
}

/// When each session was heard on this machine, by the session's storage identity
/// ([`session_key`]); one never heard has no entry.
pub type Sessions = BTreeMap<String, Heard>;

impl Heard {
    /// When the session had last been heard by `at`: a time in none of its silences, nor after it
    /// was last heard, is one it was heard around.
    fn by(&self, at: Time) -> Time {
        if self.last <= at {
            return self.last;
        }
        (self.silences.iter())
            .find(|&&(since, until)| since <= at && at < until)
            .map_or(at, |&(since, _)| since)
    }

    /// Whether the session went unheard from `start`, for [`UNHEARD`] seconds at least.
    fn lapses(&self, start: Time) -> bool {
        self.last <= start
            || (self.silences.iter())
                .any(|&(since, until)| since <= start && seconds(start, until) >= UNHEARD)
    }
}

/// How many seconds lie between `since` and `until`.
const fn seconds(since: Time, until: Time) -> u64 {
    until.unix_seconds().saturating_sub(since.unix_seconds())
}

/// When the interruption that a merge at `merged` ended started, where every agent of the Assembly
/// at work whose Yard Log is `log` had gone unheard by then, their sessions heard as `heard` says:
/// as a read then would have given it; or, where an agent had closed Yard Log, the first time from
/// the close on that every one of them had gone unheard for [`UNHEARD`] seconds, since no work on
/// the Assembly followed. None where no session of them was ever heard.
pub(crate) fn interrupted_by(log: &YardLog, merged: Time, heard: &Sessions) -> Option<Time> {
    if !figures::is_at_work(log, merged) {
        return None;
    }
    let acts = || agent_acts(&log.root).filter(|(_, at)| *at <= merged);
    let keys: BTreeSet<String> = acts()
        .map(|(agent, _)| session_key(&agent.host, &agent.session))
        .collect();
    let agents: Vec<&Heard> = keys.iter().filter_map(|key| heard.get(key)).collect();
    let closed = (log.root.closed.as_ref())
        .map(|act| act.at)
        .filter(|at| *at <= merged);
    let since = if let Some(closed) = closed {
        lapse(&agents, closed, merged)
    } else {
        let last: Vec<Option<Time>> = agents.iter().map(|agent| Some(agent.by(merged))).collect();
        let acted = acts().map(|(_, at)| at).max();
        let answered = answers(&log.root).filter(|at| *at <= merged).max();
        Standing::interruption(&last, acted, answered, merged)
    };
    since.filter(|since| *since < merged)
}

/// The first time from `from` on that every one of `agents` had gone unheard for [`UNHEARD`]
/// seconds, where that is so by `by`; none where none of them was ever heard.
fn lapse(agents: &[&Heard], from: Time, by: Time) -> Option<Time> {
    // Such a time is `from`, or one of them was heard then for the last time in a while.
    let starts = agents.iter().flat_map(|agent| {
        let silent = agent.silences.iter().map(|&(since, _)| since);
        silent.chain([agent.last])
    });
    (starts.chain((!agents.is_empty()).then_some(from)))
        .filter(|start| *start >= from && seconds(*start, by) >= UNHEARD)
        .filter(|start| agents.iter().all(|agent| agent.lapses(*start)))
        .min()
}

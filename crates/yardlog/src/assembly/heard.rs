//! When an Assembly's agents were heard, as the machine tells it, and the interruption its merge or
//! its drop ended (the Feature "Stop and resume an Assembly"). A merge may be recorded long after it
//! was made, once agents were heard again, so what stood by the merge is read here: which sessions
//! had worked on the Assembly, when each had last been heard and what the person had answered. What
//! came after the merge counts for nothing. A drop is recorded as it is made, and read the same way.

use std::collections::{BTreeMap, BTreeSet};

use super::figures;
use super::standing::{Activity, agent_acts, answers, is_unheard};
use crate::actor::act::Time;
use crate::actor::identity::session_key;
use crate::log::YardLog;

/// A stretch for which a session went unheard: when it was last heard before, and when it was heard
/// again, where it was.
pub type Silence = (Time, Option<Time>);

/// How each session was heard on this machine, by the session's storage identity ([`session_key`]):
/// its silences, the one since it was last heard first, then each after which it was heard again
/// that made it unheard ([`is_unheard`]). One never heard has no entry.
pub type Sessions = BTreeMap<String, Vec<Silence>>;

/// When the session of `silences` had last been heard by `at`: a time in none of them is one it was
/// heard around.
fn last_heard(silences: &[Silence], at: Time) -> Time {
    (silences.iter())
        .find(|(since, until)| *since <= at && until.is_none_or(|until| at < until))
        .map_or(at, |&(since, _)| since)
}

/// Whether the session of `silences` went unheard from `start` on.
fn lapses(silences: &[Silence], start: Time) -> bool {
    (silences.iter())
        .any(|(since, until)| *since <= start && until.is_none_or(|until| is_unheard(start, until)))
}

/// When the interruption that a merge or a drop at `ended` ended started, where every agent of the
/// Assembly at work whose Yard Log is `log` had gone unheard by then, their sessions heard as
/// `heard` says: as a read then would have given it; or, where an agent had closed Yard Log, the
/// first time from the close on that every one of them had gone unheard, since no work on the
/// Assembly followed. None where no session of them was ever heard.
pub(crate) fn interrupted_by(log: &YardLog, ended: Time, heard: &Sessions) -> Option<Time> {
    if !figures::is_at_work(log, ended) {
        return None;
    }
    let acts = || agent_acts(&log.root).filter(|(_, at)| *at <= ended);
    let keys: BTreeSet<String> = acts()
        .map(|(agent, _)| session_key(&agent.host, &agent.session))
        .collect();
    let agents: Vec<&[Silence]> = (keys.iter())
        .filter_map(|key| heard.get(key).map(Vec::as_slice))
        .collect();
    let closed = (log.root.closed.as_ref())
        .map(|act| act.at)
        .filter(|at| *at <= ended);
    let since = if let Some(closed) = closed {
        lapse(&agents, closed, ended)
    } else {
        let last: Vec<Option<Time>> = (agents.iter())
            .map(|silences| Some(last_heard(silences, ended)))
            .collect();
        let activity = Activity {
            acted: acts().map(|(_, at)| at).max(),
            answered: answers(log).filter(|at| *at <= ended).max(),
        };
        activity.interruption(&last, ended)
    };
    since.filter(|since| *since < ended)
}

/// The first time from `from` on that the session of every one of `agents` had gone unheard, where
/// that is so by `by`; none where none of them was ever heard.
fn lapse(agents: &[&[Silence]], from: Time, by: Time) -> Option<Time> {
    // Such a time is `from`, or one of them was heard then for the last time in a while.
    let starts = (agents.iter()).flat_map(|silences| silences.iter().map(|&(since, _)| since));
    (starts.chain((!agents.is_empty()).then_some(from)))
        .filter(|start| *start >= from && is_unheard(*start, by))
        .filter(|start| agents.iter().all(|silences| lapses(silences, *start)))
        .min()
}

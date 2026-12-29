//! What a read derives of an Assembly's cycles (the Features "Count an Assembly's cycles" and
//! "Record who took each decision"): for each cycle its time paused, waiting on the person and at
//! work, the revisions of its gated blocks, the people who worked in it, and its decisions by who
//! took them.
//!
//! A cycle's time runs from its start to its end, or to now while it is open; a cycle the merge
//! ended runs to when the Assembly was merged, where the merge records that time. An Act belongs
//! to the cycle whose starting Act it follows and whose ending Act it does not follow, so the
//! approval that ends a cycle belongs to the cycle it ends.

use crate::assembly::standing::{Standing, State};
use crate::log::{Given, Happened, Response, YardLog};
use crate::query;
use crate::record::assembly::{Assembly, Cause, Cycle, CycleEnd, Deed, Ending};
use crate::record::body::{Body, TakenBy, Verdict};
use crate::{Actor, Time};

/// The decisions of a cycle, by who took them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decided {
    pub person: usize,
    pub agent: usize,
}

/// What a read derives of one cycle; its times are in seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figures<'a> {
    pub cycle: &'a Cycle,
    pub at_work: u64,
    pub waiting: u64,
    pub paused: u64,
    /// The versions of its gated blocks sent after the person rejected the version before.
    pub revisions: usize,
    /// The persons its Acts name, by git's `user.name` and `user.email`, in the order of their
    /// first Act.
    pub people: Vec<(String, String)>,
    pub decisions: Decided,
}

/// A stretch of time, from its start to its end, in seconds since the epoch.
type Span = (u64, u64);

/// The revisions an Act of a cycle follows and does not follow: its starting and ending Acts'.
type Acts = (u64, u64);

/// The figures of each cycle of the Assembly whose Yard Log is `log`, in the order the cycles
/// started, read at `now`; `interrupted` is when the interruption the read derives started, where
/// the Assembly reads as interrupted. A plain Yard Log has none.
#[must_use]
pub fn figures(log: &YardLog, now: Time, interrupted: Option<Time>) -> Vec<Figures<'_>> {
    let Some(assembly) = log.assembly() else {
        return Vec::new();
    };
    let now = now.unix_seconds();
    let held = paused(assembly, now, interrupted);
    (assembly.cycles_in_order().into_iter())
        .map(|cycle| {
            let start = cycle.act.at.unix_seconds();
            let end = (cycle.end.as_ref()).map_or(now, |end| ended(assembly, end).unix_seconds());
            let span = (start, end.max(start));
            let acts = (
                cycle.act.revision,
                cycle.end.as_ref().map_or(u64::MAX, |end| end.act.revision),
            );
            let paused = overlap(&held, span);
            let waiting = waiting(log, span, &held, now);
            Figures {
                cycle,
                at_work: (span.1 - span.0).saturating_sub(paused + waiting),
                waiting,
                paused,
                revisions: revisions(log, acts),
                people: people(log, assembly, acts),
                decisions: decided(log, acts),
            }
        })
        .collect()
}

/// When a cycle of `assembly` that ended with `end` stops counting: a cycle the merge ended, when
/// the Assembly was merged; any other, at its ending Act.
fn ended(assembly: &Assembly, end: &CycleEnd) -> Time {
    let merged = match end.how {
        Ending::Merged => merged_at(assembly),
        _ => None,
    };
    merged.unwrap_or(end.act.at)
}

/// When `assembly` was merged, where its merge is recorded: when that record was made, where it
/// gives no time.
#[must_use]
pub fn merged_at(assembly: &Assembly) -> Option<Time> {
    let merged = assembly.merged.as_ref()?;
    Some(merged.at.unwrap_or(merged.act.at))
}

/// When the figures of the Assembly whose Yard Log is `log`, standing as `standing` says, read at
/// `now`, count up to: a shipped Assembly whose merge is not recorded counts its last cycle to the
/// last change its Yard Log holds; any other counts to `now`.
#[must_use]
pub fn counted_to(log: &YardLog, standing: &Standing<'_>, now: Time) -> Time {
    if standing.state == State::Shipped && standing.assembly.merged.is_none() {
        now.min(last_change(log))
    } else {
        now
    }
}

/// When Yard Log `log` last changed: its latest Act, leaving out a publish recorded on another
/// branch after the merge, and a settling, which only tidies Yard Log up after git merged it, at
/// whatever time a command next opened it.
#[must_use]
pub fn last_change(log: &YardLog) -> Time {
    let publish = query::published_after_close(log)
        .map(|block| block.versions.iter().map(|version| version.act.revision))
        .into_iter()
        .flatten();
    let settlings = log
        .root
        .settlings
        .iter()
        .map(|settling| settling.act.revision);
    let left_out: Vec<u64> = publish.chain(settlings).collect();
    (log.root.acts.iter())
        .filter(|act| !left_out.contains(&act.revision))
        .map(|act| act.at)
        .max()
        .unwrap_or(log.root.opened.at)
}

/// Whether an Act at `revision` belongs to the cycle whose Acts are `acts`.
const fn within(revision: u64, (start, end): Acts) -> bool {
    start < revision && revision <= end
}

/// The spans `spans` cover, merged where they meet, in order.
fn merged(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    let mut joined: Vec<Span> = Vec::new();
    for (start, end) in spans {
        match joined.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

/// How much of `span` the merged `spans` cover.
fn overlap(spans: &[Span], span: Span) -> u64 {
    spans
        .iter()
        .map(|&(start, end)| end.min(span.1).saturating_sub(start.max(span.0)))
        .sum()
}

/// When the Assembly was paused: each pause from its start, or the start of the interruption it
/// records, to its resume, or to `now` while it lasts; and the interruption the read derives.
fn paused(assembly: &Assembly, now: u64, interrupted: Option<Time>) -> Vec<Span> {
    let recorded = assembly.pauses.iter().map(|pause| {
        let start = pause.since.unwrap_or(pause.deed.act.at).unix_seconds();
        let end = (pause.resumed.as_ref()).map_or(now, |resume| resume.deed.act.at.unix_seconds());
        (start, end.max(start))
    });
    let derived = interrupted.map(|since| (since.unix_seconds(), now));
    merged(recorded.chain(derived).collect())
}

/// When a submission of `log` was open: from its send to its answer or withdrawal, or to `now`
/// while it is open.
fn open(log: &YardLog, now: u64) -> Vec<Span> {
    let open = log.root.submissions.iter().filter_map(|submission| {
        let sent = submission.changes.first()?.act.at.unix_seconds();
        let closed = submission
            .changes
            .iter()
            .find(|change| matches!(change.what, Happened::Answered | Happened::Withdrawn))
            .map_or(now, |change| change.act.at.unix_seconds());
        Some((sent, closed.max(sent)))
    });
    merged(open.collect())
}

/// Whether the Assembly whose Yard Log is `log` was at work at `at`, whatever came after: neither
/// was a pause of it open then, nor a submission, which waits on the person.
pub(super) fn is_at_work(log: &YardLog, at: Time) -> bool {
    let at = at.unix_seconds();
    let during = |spans: Vec<Span>| (spans.into_iter()).any(|(start, end)| start <= at && at < end);
    log.assembly().is_some_and(|assembly| {
        !during(paused(assembly, u64::MAX, None)) && !during(open(log, u64::MAX))
    })
}

/// How long, outside the `pauses`, a submission was open during `span`, read at `now`.
fn waiting(log: &YardLog, span: Span, pauses: &[Span], now: u64) -> u64 {
    open(log, now)
        .into_iter()
        .map(|(start, end)| (start.max(span.0), end.min(span.1)))
        .filter(|(start, end)| start < end)
        .map(|clipped| (clipped.1 - clipped.0) - overlap(pauses, clipped))
        .sum()
}

/// Whether `response` is the person's rejection.
const fn rejects(response: &Response) -> bool {
    matches!(
        response.given,
        Given::Outcome {
            verdict: Verdict::Rejected,
            ..
        }
    )
}

/// The versions of the gated blocks written in the cycle whose Acts are `acts` after the person
/// rejected, in that cycle, the version before them.
fn revisions(log: &YardLog, acts: Acts) -> usize {
    let gated = log
        .blocks()
        .filter(|block| super::gates::served(block).is_some());
    gated
        .map(|block| {
            let versions = block.ordered();
            versions
                .windows(2)
                .filter(|pair| {
                    let (before, after) = (pair[0].act.revision, pair[1].act.revision);
                    within(after, acts)
                        && block.responses.iter().any(|response| {
                            let at = response.act.revision;
                            rejects(response) && before < at && at < after && within(at, acts)
                        })
                })
                .count()
        })
        .sum()
}

/// The persons the answers, outcomes and Deeds of the cycle whose Acts are `acts` name, each once,
/// in the order of their first Act. An interruption is no one's Deed: a person it names only
/// opened Yard Log once the merge had ended it.
fn people(log: &YardLog, assembly: &Assembly, acts: Acts) -> Vec<(String, String)> {
    let answered = log
        .blocks()
        .flat_map(|block| &block.responses)
        .map(|response| &response.act);
    let deeds = (assembly.pauses.iter())
        .filter(|pause| pause.cause == Cause::Person)
        .flat_map(|pause| {
            std::iter::once(&pause.deed).chain(pause.resumed.as_ref().map(|r| &r.deed))
        })
        .chain(assembly.returns.iter().map(|back| &back.deed))
        .map(|deed: &Deed| &deed.act);
    let mut named: Vec<_> = answered
        .chain(deeds)
        .filter(|act| within(act.revision, acts))
        .filter_map(|act| match &act.actor {
            Actor::Person { name, email } => Some((act.revision, (name.clone(), email.clone()))),
            Actor::Agent(_) => None,
        })
        .collect();
    named.sort_by_key(|(revision, _)| *revision);
    let mut people: Vec<(String, String)> = Vec::new();
    for (_, person) in named {
        if !people.contains(&person) {
            people.push(person);
        }
    }
    people
}

/// The decisions first written in the cycle whose Acts are `acts`, by who took them.
fn decided(log: &YardLog, acts: Acts) -> Decided {
    let mut decided = Decided::default();
    for block in log.blocks() {
        let Body::Decision(decision) = &block.current().body else {
            continue;
        };
        let first = block.ordered()[0].act.revision;
        match (&decision.taken_by, within(first, acts)) {
            (Some(TakenBy::Person { .. }), true) => decided.person += 1,
            (Some(TakenBy::Agent { .. }), true) => decided.agent += 1,
            _ => {}
        }
    }
    decided
}

//! The merge an Assembly waits on the person for (the Features "Follow an Assembly along the line"
//! and "Count an Assembly's cycles"): at Ship, with its pull request recorded `open` and no task of
//! Ship active, it waits on the person, who merges wherever the repository merges, as it waits on
//! an answer. Its agent has nothing to do until the merge, so its time is the person's.

use crate::Time;
use crate::log::{Block, StageFile, YardLog};
use crate::query;
use crate::record::assembly::PullRequest;
use crate::record::body::Body;
use crate::record::line::SHIP;

/// A stretch of time, from its start to its end, in seconds since the epoch.
type Span = (u64, u64);

/// The pull request whose merge the Assembly of `log` waits on the person for: its latest record,
/// where that is `open`, while the Assembly is at Ship and no task of Ship is active.
#[must_use]
pub fn awaited(log: &YardLog) -> Option<&PullRequest> {
    let assembly = log.assembly()?;
    let at_ship = (assembly.current()).is_some_and(|cycle| cycle.station.as_str() == SHIP);
    let latest = assembly.pulls.last().filter(|pull| is_open(pull))?;
    let working = ship_tasks(log).any(query::is_active);
    (at_ship && !working).then_some(latest)
}

/// When the Assembly of `log` waited on the merge of its pull request, by `now`: from each record
/// of it `open` to the record after it, or to `now`, less the time a task of Ship was active. It
/// waits only at Ship, so a caller counts these only within a cycle at Ship.
pub(crate) fn spans(log: &YardLog, now: u64) -> Vec<Span> {
    let Some(assembly) = log.assembly() else {
        return Vec::new();
    };
    let pulls = &assembly.pulls;
    let mut open = pulls
        .iter()
        .enumerate()
        .filter(|(_, pull)| is_open(pull))
        .peekable();
    if open.peek().is_none() {
        return Vec::new();
    }
    let waited = open.map(|(at, pull)| {
        let start = pull.act.at.unix_seconds();
        let next = pulls
            .get(at + 1)
            .map_or(now, |next| next.act.at.unix_seconds());
        (start, next.max(start))
    });
    let worked: Vec<Span> = ship_tasks(log)
        .flat_map(query::executions)
        .map(|run| {
            let start = run.started.unix_seconds();
            let end = run.ended.map_or(now, Time::unix_seconds);
            (start, end.max(start))
        })
        .collect();
    waited.flat_map(|span| less(span, &worked)).collect()
}

/// Whether the forge gave `pull` as `open`, which a record keeps in lowercase.
fn is_open(pull: &PullRequest) -> bool {
    pull.state == "open"
}

/// The tasks of the stages of Ship in `log`.
fn ship_tasks(log: &YardLog) -> impl Iterator<Item = &Block> {
    let at_ship = |file: &&StageFile| {
        matches!(&file.stage.current().body,
                 Body::Stage(stage) if stage.station.as_ref().is_some_and(|at| at.as_str() == SHIP))
    };
    let blocks = log
        .stages
        .iter()
        .filter(at_ship)
        .flat_map(|file| &file.blocks);
    blocks.filter(|block| matches!(block.current().body, Body::Task(_)))
}

/// What of `span` none of `holes` covers, in order.
fn less(span: Span, holes: &[Span]) -> Vec<Span> {
    let mut left = vec![span];
    for &(start, end) in holes {
        left = (left.into_iter())
            .flat_map(|(from, to)| {
                if end <= from || to <= start {
                    return vec![(from, to)];
                }
                let parts = [(from, start), (end, to)];
                parts.into_iter().filter(|(s, e)| s < e).collect()
            })
            .collect();
    }
    left
}

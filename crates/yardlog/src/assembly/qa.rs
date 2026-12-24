//! QA (the Feature "Check the work at QA"): an issue's options are QA and each station before
//! it, and its answer sends the Assembly to the station the person picked; an issue reads as
//! closed once a later run of its check passes, a later `findings` view no longer holds its
//! finding, or a task that names it in `closes` is done, and until then is left for the station
//! the person answered it with; the ship request waits while a check declared at QA has no
//! passing last run in QA's last cycle or an issue is open; and QA's proof is the `trace` view
//! recorded in that cycle. What an earlier cycle of QA showed is of the work as it then was, so
//! neither its runs nor its views count; nor does a run made before the latest change of the
//! merge base the Assembly keeps with its base, a rebase (the Feature "Follow the base").

use std::ops::RangeInclusive;

use serde_json::Value;

use crate::assembly::titles;
use crate::log::{Block, Given, Run, YardLog};
use crate::record::assembly::Cycle;
use crate::record::body::{Body, Choice, Issue, TaskState, View};
use crate::record::keys::{BlockKey, RunKey};
use crate::record::line::{Line, QA, StationId};

/// What closed an issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closure {
    /// A later run of the same check, which passed.
    Run(RunKey),
    /// A later `findings` view, which no longer holds the finding.
    View(BlockKey),
    /// A task that names the issue in `closes`, done, with the commit that completed it.
    Task {
        task: BlockKey,
        commit: Option<String>,
    },
}

/// The options of an issue raised on `line` in the Yard Log `log`: QA and each station before it
/// that the Assembly may be sent back to, by their titles, QA first and the earliest last. A
/// sub-assembly is sent back no further than Build.
#[must_use]
pub fn options(log: &YardLog, line: &Line) -> Vec<Choice> {
    let at = line.stations.iter().position(|s| s.id.as_str() == QA);
    let stations = line.stations[..=at.unwrap_or(0)].iter().enumerate().rev();
    stations
        .filter(|(at, _)| !super::returns::kept_from(log, *at, false))
        .map(|(_, station)| Choice {
            label: titles::of_station(station).to_owned(),
            detail: Some(if station.id.as_str() == QA {
                "Keep the Assembly at QA.".to_owned()
            } else {
                format!("Send the Assembly back to {}.", titles::of_station(station))
            }),
            recommended: false,
        })
        .collect()
}

/// The station an issue's answer picks on `line` by the first of the labels `chosen`: its title as
/// it is shown, or as the line keeps it, which an issue raised before the station was renamed offers.
#[must_use]
pub fn picked<'a>(line: &'a Line, chosen: &[String]) -> Option<&'a StationId> {
    let chosen = chosen.first()?;
    (line.stations.iter())
        .find(|station| titles::of_station(station) == chosen || station.title == *chosen)
        .map(|station| &station.id)
}

/// Whether the stage file holding the block `key` is one of QA.
fn at_qa(log: &YardLog, key: BlockKey) -> bool {
    log.station_of(key).is_some_and(|s| s.as_str() == QA)
}

/// The runs of QA's stages, in the order they started.
fn qa_runs(log: &YardLog) -> impl Iterator<Item = &Run> {
    (log.stages.iter())
        .filter(|file| at_qa(log, file.stage.key))
        .flat_map(|file| &file.runs)
}

/// Every run of Yard Log.
fn all_runs(log: &YardLog) -> impl Iterator<Item = &Run> {
    log.stages.iter().flat_map(|file| &file.runs)
}

/// Whether `run` ended with the exit code 0.
fn passed(run: &Run) -> bool {
    run.end.as_ref().is_some_and(|end| end.exit == 0)
}

/// What closed the issue the question `question` raises, where something did.
#[must_use]
pub fn closure(log: &YardLog, question: &Block) -> Option<Closure> {
    let Body::Question(asked) = &question.current().body else {
        return None;
    };
    let by_its_own = match asked.issue.as_ref()? {
        Issue::Run(key) => {
            let failed = all_runs(log).find(|run| run.key == *key)?;
            (all_runs(log))
                .filter(|run| run.act.revision > failed.act.revision && run.check == failed.check)
                .find(|run| passed(run))
                .map(|run| Closure::Run(run.key))
        }
        Issue::Finding { view, rule, node } => {
            let (_, held) = log.block(*view)?;
            let since = held.current().act.revision;
            (log.blocks())
                .filter(|block| block.current().act.revision > since)
                .find(|block| match &block.current().body {
                    Body::Loft(loft) if loft.view == View::Findings => {
                        !holds(&Value::from(&loft.report), rule, node.as_ref())
                    }
                    _ => false,
                })
                .map(|block| Closure::View(block.key))
        }
        Issue::Review(_) => None,
    };
    by_its_own.or_else(|| closed_by_task(log, question.key))
}

/// The done task that names the issue `key` in `closes`, with the commit that completed it.
fn closed_by_task(log: &YardLog, key: BlockKey) -> Option<Closure> {
    log.blocks().find_map(|block| match &block.current().body {
        Body::Task(task) if task.closes == Some(key) && task.state == TaskState::Done => {
            Some(Closure::Task {
                task: block.key,
                commit: task.commit.clone(),
            })
        }
        _ => None,
    })
}

/// Whether the report of a `findings` view holds a finding of `rule` naming `node`, or naming no
/// node where `node` is none.
fn holds(report: &Value, rule: &str, node: Option<&crate::record::keys::Key>) -> bool {
    let findings = report["check"]["findings"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    findings.iter().any(|finding| {
        let subjects = finding["subjects"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        finding["rule"] == rule
            && node.map_or(subjects.is_empty(), |node| {
                let key = node.to_string();
                subjects
                    .iter()
                    .any(|subject| subject["key"] == key.as_str())
            })
    })
}

/// The questions of QA that raise an issue.
fn issues(log: &YardLog) -> impl Iterator<Item = &Block> {
    (log.blocks())
        .filter(|block| at_qa(log, block.key))
        .filter(|block| matches!(&block.current().body, Body::Question(q) if q.issue.is_some()))
}

/// The questions of QA that raise an issue that is still open.
#[must_use]
pub fn open_issues(log: &YardLog) -> Vec<&Block> {
    (issues(log))
        .filter(|block| closure(log, block).is_none())
        .collect()
}

/// The issues still open that the person answered with `station`: those left for it.
#[must_use]
pub fn left_for<'a>(log: &'a YardLog, station: &StationId) -> Vec<&'a Block> {
    let Some(assembly) = log.assembly() else {
        return Vec::new();
    };
    let answered_with = |block: &Block| match crate::query::counted(log, block).map(|r| &r.given) {
        Some(Given::Answer { chosen, .. }) => picked(&assembly.line, chosen) == Some(station),
        _ => false,
    };
    (issues(log))
        .filter(|block| answered_with(block))
        .filter(|block| closure(log, block).is_none())
        .collect()
}

/// The checks declared at QA, each once, in the order declared.
#[must_use]
pub fn declared(log: &YardLog) -> Vec<&str> {
    let all = (log.stages.iter())
        .filter(|file| at_qa(log, file.stage.key))
        .filter_map(|file| match &file.stage.current().body {
            Body::Stage(stage) => Some(&stage.checks),
            _ => None,
        })
        .flatten();
    let mut checks: Vec<&str> = Vec::new();
    for check in all {
        if !checks.contains(&check.as_str()) {
            checks.push(check);
        }
    }
    checks
}

/// The revision of the write that found the latest change of the merge base the Assembly keeps
/// with its base, a rebase (the Feature "Follow the base"); none while it keeps the first it found.
#[must_use]
pub fn rebased_at(log: &YardLog) -> Option<u64> {
    let kept = &log.assembly()?.merge_bases;
    (kept.len() > 1)
        .then(|| kept.last())
        .flatten()
        .map(|kept| kept.act.revision)
}

/// The last run of `check` at QA that started within QA's last cycle, and not before the latest
/// rebase, where one did.
#[must_use]
pub fn last_run<'a>(log: &'a YardLog, check: &str) -> Option<&'a Run> {
    last_run_from(log, check, rebased_at(log).unwrap_or(0))
}

/// The last run of `check` at QA that started within QA's last cycle, at the revision `from` or
/// after it, where one did.
#[must_use]
pub fn last_run_from<'a>(log: &'a YardLog, check: &str, from: u64) -> Option<&'a Run> {
    let within = revisions(last_cycle(log)?);
    qa_runs(log)
        .filter(|run| run.check == check && within.contains(&run.act.revision))
        .filter(|run| run.act.revision >= from)
        .max_by_key(|run| (run.act.revision, run.act.at))
}

/// The checks declared at QA whose last run in QA's last cycle, since the latest rebase, did not
/// pass: one that never ran in it, failed, or has no end, as one interrupted or still running.
#[must_use]
pub fn unpassed(log: &YardLog) -> Vec<&str> {
    unpassed_from(log, rebased_at(log).unwrap_or(0))
}

/// The checks declared at QA whose last run in QA's last cycle, at the revision `from` or after
/// it, did not pass.
#[must_use]
pub fn unpassed_from(log: &YardLog, from: u64) -> Vec<&str> {
    (declared(log).into_iter())
        .filter(|check| !last_run_from(log, check, from).is_some_and(passed))
        .collect()
}

/// QA's last cycle, where the Assembly reached QA.
#[must_use]
pub fn last_cycle(log: &YardLog) -> Option<&Cycle> {
    (log.assembly()?.cycles_in_order().into_iter()).rfind(|cycle| cycle.station.as_str() == QA)
}

/// The revisions of Yard Log made within `cycle`, from its start to its end, or on where it has
/// not ended.
fn revisions(cycle: &Cycle) -> RangeInclusive<u64> {
    let to = cycle.end.as_ref().map_or(u64::MAX, |end| end.act.revision);
    cycle.act.revision..=to
}

/// QA's proof: the last `trace` view of QA recorded within QA's last cycle, where one was; none
/// where QA's last cycle recorded none.
#[must_use]
pub fn proof(log: &YardLog) -> Option<&Block> {
    let within = revisions(last_cycle(log)?);
    (log.blocks())
        .filter(|block| at_qa(log, block.key))
        .filter(
            |block| matches!(&block.current().body, Body::Loft(loft) if loft.view == View::Trace),
        )
        .filter(|block| within.contains(&block.current().act.revision))
        .max_by_key(|block| block.current().act.revision)
}

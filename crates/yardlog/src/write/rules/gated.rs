//! The rules an Assembly's line holds a batch to: a stage whose station lies past a gate that has
//! not passed, or past a station the Assembly has not been at, is not made active, nor one of a
//! station after the Assembly's while a block waits on the person, nor a task of a station whose
//! opening gate has not passed; an agreed intent is not rewritten while the Assembly is past
//! Order; and a new stage goes among the stages of its own station. A plain Yard Log takes none
//! of them.

use super::stations::{station_of_stage as station_of, words};
use crate::assembly::gates::{passing, served};
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::query;
use crate::record::assembly::Assembly;
use crate::record::body::{Body, Status, TaskState};
use crate::record::line::{INTENT_AGREED, Line, StationId};

/// The faults of one block of a batch for the line.
pub(super) fn faults(log: &YardLog, inputs: &[Input], input: &Input) -> Vec<Fault> {
    let Some(assembly) = log.assembly() else {
        return Vec::new();
    };
    let line = &assembly.line;
    let held = log.find(&input.id).map(|block| &block.current().body);
    match &input.request {
        Request::Stage(stage) => {
            let mut faults = Vec::new();
            let was_active = matches!(held, Some(Body::Stage(old)) if old.status == Status::Active);
            let station = stage.station.as_ref().or(match held {
                Some(Body::Stage(old)) => old.station.as_ref(),
                _ => None,
            });
            // A return leaves the stages of the stations after it as they were: one still active
            // there takes the Assembly on as one made active does.
            let ahead = || station.is_some_and(|station| lies_ahead(log, line, station));
            if stage.status == Status::Active && (!was_active || ahead()) {
                faults.extend(station.and_then(|station| {
                    past_gate(log, line, input, station)
                        .or_else(|| skipping(log, line, input, station))
                }));
                faults.extend(station.and_then(|station| left_waiting(log, line, input, station)));
            }
            if held.is_none() {
                faults.extend(station.and_then(|station| after(log, inputs, input, station)));
            }
            faults
        }
        Request::Task { task, .. } => {
            let was_active =
                matches!(held, Some(Body::Task(old)) if old.state == TaskState::Active);
            if task.state != TaskState::Active || was_active {
                return Vec::new();
            }
            stage_station(log, inputs, input)
                .and_then(|station| unopened(log, line, input, &station))
                .into_iter()
                .collect()
        }
        Request::Approval(approval) => intent_rewrite(log, input, &approval.markdown)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether `station` comes after the one the Assembly is at.
fn lies_ahead(log: &YardLog, line: &Line, station: &StationId) -> bool {
    let place = |station| line.station(station).map(|(at, _)| at);
    let current = log.assembly().and_then(Assembly::current);
    current.is_some_and(|current| place(station) > place(&current.station))
}

/// The station of the stage that holds the block `input` writes.
fn stage_station(log: &YardLog, inputs: &[Input], input: &Input) -> Option<StationId> {
    if let Some(stage) = &input.stage {
        return station_of(log, inputs, stage);
    }
    let key = log.find(&input.id)?.key;
    log.station_of(key).cloned()
}

/// A stage made active whose station lies past a gate that has not passed.
fn past_gate(log: &YardLog, line: &Line, input: &Input, station: &StationId) -> Option<Fault> {
    let (at, _) = line.station(station)?;
    let gate = line
        .gates_before(at)
        .into_iter()
        .find(|gate| passing(log, gate).is_none())?;
    Some(Fault::at(
        input,
        "status",
        format!(
            "the stage's station `{station}` lies past the gate `{gate}`, which the person has \
             not passed: make it active once they approve the block that serves the gate"
        ),
    ))
}

/// A stage made active whose station lies more than one past the Assembly's: no gate ends Build or
/// QA, so nothing else keeps the Assembly from passing over the station between.
fn skipping(log: &YardLog, line: &Line, input: &Input, station: &StationId) -> Option<Fault> {
    let (at, _) = line.station(station)?;
    let current = &log.assembly()?.current()?.station;
    let (here, _) = line.station(current)?;
    let skipped = line
        .stations
        .get(here + 1..at)
        .filter(|between| !between.is_empty())?;
    Some(Fault::at(
        input,
        "status",
        format!(
            "the Assembly is at `{current}`, and `{station}` comes after {}: take the stations in \
             turn, making a stage of the next one active first",
            words(skipped)
        ),
    ))
}

/// A stage made active whose station lies after the Assembly's while a block waits on the person.
fn left_waiting(log: &YardLog, line: &Line, input: &Input, station: &StationId) -> Option<Fault> {
    let current = log.assembly()?.current()?;
    let blocks = lies_ahead(log, line, station)
        .then(|| query::waiting_ids(log))
        .flatten()?;
    Some(Fault::at(
        input,
        "status",
        format!(
            "the Assembly leaves `{}` once no block waits on the person: make the stage active \
             once they answer or decide {blocks}",
            current.station
        ),
    ))
}

/// A task made active at a station whose opening gate has not passed.
fn unopened(log: &YardLog, line: &Line, input: &Input, station: &StationId) -> Option<Fault> {
    let (at, _) = line.station(station)?;
    let gate = line
        .opening_gate(at)
        .filter(|gate| passing(log, gate).is_none())?;
    Some(Fault::at(
        input,
        "state",
        format!(
            "the task's station `{station}` opens with the gate `{gate}`, which the person has \
             not passed: make it active once they approve the block that serves the gate"
        ),
    ))
}

/// A new stage placed after a stage of another station.
fn after(log: &YardLog, inputs: &[Input], input: &Input, station: &StationId) -> Option<Fault> {
    let after = input.after.as_ref()?;
    let theirs = station_of(log, inputs, after)?;
    (&theirs != station).then(|| {
        Fault::at(
            input,
            "after",
            format!(
                "names the stage `{after}` of the station `{theirs}`, and a stage of `{station}` \
                 goes among the stages of `{station}`"
            ),
        )
    })
}

/// The Markdown of an agreed intent rewritten while the Assembly is past Order.
fn intent_rewrite(log: &YardLog, input: &Input, markdown: &str) -> Option<Fault> {
    let block = log.find(&input.id)?;
    if served(block).is_none_or(|gate| gate.as_str() != INTENT_AGREED) {
        return None;
    }
    let Body::Approval(held) = &block.current().body else {
        return None;
    };
    let assembly = log.assembly()?;
    let past_order = assembly
        .current()
        .and_then(|cycle| assembly.line.station(&cycle.station))
        .is_some_and(|(at, _)| at > 0);
    (past_order && held.markdown != markdown).then(|| {
        Fault::at(
            input,
            "markdown",
            "an agreed intent changes only once the Assembly is sent back to Order",
        )
    })
}

/// Where a new stage of an Assembly that names no place goes: after the last stage of its
/// station, or of the nearest station before it.
pub(in crate::write) fn place(log: &YardLog, input: &Input) -> Option<usize> {
    let line = &log.assembly()?.line;
    let Request::Stage(stage) = &input.request else {
        return None;
    };
    let (own, _) = line.station(stage.station.as_ref()?)?;
    let last = log.stages.iter().rposition(|file| {
        let Body::Stage(held) = &file.stage.current().body else {
            return false;
        };
        held.station
            .as_ref()
            .and_then(|station| line.station(station))
            .is_some_and(|(at, _)| at <= own)
    });
    Some(last.map_or(0, |at| at + 1))
}

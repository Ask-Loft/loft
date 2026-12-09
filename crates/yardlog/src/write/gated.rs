//! The rules an Assembly's line holds a batch to: a stage whose station lies past a gate that has
//! not passed is not made active, nor one of a station after the Assembly's while a block waits on
//! the person, nor a task of a station whose opening gate has not passed; an
//! agreed intent is not rewritten while the Assembly is past Order; and a new stage goes among
//! the stages of its own station; and the ship request is not sent while a check of QA has not
//! passed or an issue is open. A plain Yard Log takes none of them.

use super::stations::station_of_stage as station_of;
use crate::assembly::gates::{passing, served};
use crate::assembly::qa;
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::query::{self, spec_view};
use crate::record::body::{Body, Status, TaskState};
use crate::record::line::{INTENT_AGREED, Line, SHIP_APPROVED, SPEC_APPROVED, StationId};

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
            if stage.status == Status::Active && !was_active {
                faults.extend(station.and_then(|station| past_gate(log, line, input, station)));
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

/// A stage made active whose station lies after the Assembly's while a block waits on the person.
fn left_waiting(log: &YardLog, line: &Line, input: &Input, station: &StationId) -> Option<Fault> {
    let (at, _) = line.station(station)?;
    let current = log.assembly()?.current()?;
    let (here, _) = line.station(&current.station)?;
    let blocks = (at > here).then(|| query::waiting_ids(log)).flatten()?;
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

/// The approvals serving spec approved that a batch sends with no `spec-change` view of the
/// tree's state root, `state_root`, placed before them in their stage, as the batch leaves Yard
/// Log `next`: the view is the Assembly's spec diff, so it is recorded first.
pub(super) fn unviewed(
    next: &YardLog,
    inputs: &[Input],
    send: bool,
    state_root: Option<&str>,
) -> Vec<Fault> {
    if !send || next.assembly().is_none() {
        return Vec::new();
    }
    inputs
        .iter()
        .filter(|input| {
            let Some(block) = next.find(&input.id) else {
                return false;
            };
            let viewed =
                spec_view(next, block.key).and_then(|(_, recorded)| recorded.state_root.as_deref());
            served(block).is_some_and(|gate| gate.as_str() == SPEC_APPROVED)
                && (state_root.is_none() || viewed != state_root)
        })
        .map(|input| {
            Fault::at(
                input,
                "gate",
                "an approval serving `spec-approved` follows a `spec-change` view of the \
                 specification as it now stands: record that view in its stage before it, then \
                 send the approval",
            )
        })
        .collect()
}

/// The ship requests a batch sends while a check declared at QA has no passing last run there,
/// an interrupted or running one counting as failed, or an issue of QA is open, as the batch
/// leaves Yard Log `next`: each names the check or the issue that holds it back.
pub(super) fn held_back(next: &YardLog, inputs: &[Input], send: bool) -> Vec<Fault> {
    if !send || next.assembly().is_none() {
        return Vec::new();
    }
    let requests: Vec<&Input> = (inputs.iter())
        .filter(|input| {
            next.find(&input.id)
                .and_then(served)
                .is_some_and(|gate| gate.as_str() == SHIP_APPROVED)
        })
        .collect();
    let Some(input) = requests.first() else {
        return Vec::new();
    };
    let checks = qa::unpassed(next).into_iter().map(|check| {
        format!(
            "the check `{check}` declared at QA has no passing last run there: run it again until \
             it passes, then send the ship request"
        )
    });
    let issues = qa::open_issues(next).into_iter().map(|issue| {
        format!(
            "the issue `{}` is open: close it, or have the person send it to an earlier station, \
             then send the ship request",
            issue.id
        )
    });
    checks
        .chain(issues)
        .map(|message| Fault::at(input, "gate", message))
        .collect()
}

/// Where a new stage of an Assembly that names no place goes: after the last stage of its
/// station, or of the nearest station before it.
pub(super) fn place(log: &YardLog, input: &Input) -> Option<usize> {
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

//! What a block of an Assembly is refused without, so that no record leaves the line with nothing
//! to go on from: a block of a station that keeps a gate for its kind names that gate and says
//! what the person decides, a new task of Build names the spec nodes it serves, a decision says
//! who took it and, where the agent took it alone past Intent, the spec nodes it bears on, and a
//! task that is dropped says why. A review, which reads the whole change, is asked for no node. A
//! task mirrored from an agent's own list, which knows no spec node and gives no reason, is asked
//! for neither, but for the nodes of a review it makes other work. A plain Yard Log is held to one
//! rule alone: a reason belongs to a dropped task.

use super::super::resolve::task_type;
use super::stations::{holder, station_of_input};
use crate::assembly::Facts;
use crate::assembly::gates::served;
use crate::input::{Fault, Input, Request, Taker};
use crate::log::YardLog;
use crate::record::body::{Body, Task, TaskState, TaskType};
use crate::record::keys::Key;
use crate::record::line::{BUILD, GateId, Line, StationGate};

/// The faults of one block of a batch for what it leaves out.
pub(super) fn faults(log: &YardLog, inputs: &[Input], input: &Input, facts: &Facts) -> Vec<Fault> {
    let line = log.assembly().map(|assembly| &assembly.line);
    if let Request::Task { task, kind, .. } = &input.request {
        return match line {
            Some(_) => work(log, inputs, input, task, *kind, facts.mirrored),
            None => misplaced_reason(input, task).into_iter().collect(),
        };
    }
    let Some(line) = line else {
        return Vec::new();
    };
    let found = match &input.request {
        Request::Approval(approval) => {
            let gate = approval.gate.as_ref();
            let words = (!super::answer::stands_for_words(log, input, approval))
                .then_some(approval.markdown.as_str());
            decided(log, inputs, input, line, gate, words)
        }
        Request::Plan(plan) => {
            let gate = plan.gate.as_ref();
            decided(log, inputs, input, line, gate, Some(&plan.markdown))
        }
        Request::Decision {
            taken_by, bears_on, ..
        } => taken(log, inputs, input, line, *taken_by, bears_on),
        _ => None,
    };
    found.into_iter().collect()
}

/// A block the person decides for its station's gate: it names the gate, or keeps the one it
/// held, and its text `markdown` is not blank, save where it needs none.
fn decided(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    line: &Line,
    given: Option<&GateId>,
    markdown: Option<&str>,
) -> Option<Fault> {
    let held = log.find(&input.id).and_then(served);
    let Some(gate) = given.or(held) else {
        let id = station_of_input(log, inputs, input)?;
        let (_, station) = line.station(&id)?;
        let gate = (station.gate.as_ref().map(StationGate::id))
            .filter(|gate| holder(gate) == input.request.kind())?;
        return Some(Fault::at(
            input,
            "gate",
            format!(
                "is required: a `{}` of a stage of `{id}` serves the gate `{gate}`, and the \
                 person's approval passes nothing without it",
                input.request.kind().as_str()
            ),
        ));
    };
    markdown?.trim().is_empty().then(|| {
        Fault::at(
            input,
            "markdown",
            format!("is blank: the person decides the gate `{gate}` by what its block says"),
        )
    })
}

/// A decision: it says who took it, and a new one the agent took alone past the line's first
/// station names the spec nodes it bears on.
fn taken(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    line: &Line,
    by: Option<Taker>,
    bears_on: &[Key],
) -> Option<Fault> {
    let Some(by) = by else {
        return Some(Fault::at(
            input,
            "takenBy",
            "a decision of an Assembly says who took it: `agent` or `person`",
        ));
    };
    let is_new = log.find(&input.id).is_none();
    let past_first = || {
        (station_of_input(log, inputs, input).as_ref())
            .and_then(|station| line.station(station))
            .is_some_and(|(at, _)| at > 0)
    };
    (is_new && by == Taker::Agent && bears_on.is_empty() && past_first()).then(|| {
        Fault::at(
            input,
            "bearsOn",
            "is required: a decision the agent takes alone names the spec nodes it bears on, by \
             their keys",
        )
    })
}

/// A task of an Assembly: a new one of Build names the spec nodes it serves, unless it is a review,
/// and one that is dropped says why. A review that names none is held to it as it is given another
/// type, `kind`, `mirrored` or not, so that the type is no way around the nodes.
fn work(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    task: &Task,
    kind: Option<TaskType>,
    mirrored: bool,
) -> Vec<Fault> {
    let held = log
        .find(&input.id)
        .and_then(|block| match &block.current().body {
            Body::Task(held) => Some(held),
            _ => None,
        });
    let at_build =
        || station_of_input(log, inputs, input).is_some_and(|station| station.as_str() == BUILD);
    let mut faults: Vec<Fault> = misplaced_reason(input, task).into_iter().collect();
    let owes_nodes = held.map_or(!mirrored, |held| {
        held.kind == TaskType::Review && held.serves.is_empty()
    });
    let is_review = task_type(kind, held) == TaskType::Review;
    if owes_nodes && !is_review && task.serves.is_empty() && at_build() {
        faults.push(Fault::at(
            input,
            "serves",
            format!(
                "is required: a task of `{BUILD}` names the spec nodes it serves, by their keys, \
                 so that its work is mapped onto the specification; only a task of the type \
                 `review` may name none"
            ),
        ));
    }
    let was_dropped = held.is_some_and(|held| held.state == TaskState::Dropped);
    let owes_reason = !mirrored && !was_dropped;
    if task.state == TaskState::Dropped && task.reason.is_none() && owes_reason {
        faults.push(Fault::at(
            input,
            "reason",
            "is required: say why the task is dropped",
        ));
    }
    faults
}

/// A reason given for a task that is not dropped.
fn misplaced_reason(input: &Input, task: &Task) -> Option<Fault> {
    (task.reason.is_some() && task.state != TaskState::Dropped).then(|| {
        Fault::at(
            input,
            "reason",
            format!(
                "says why a task is dropped, and this one is `{}`",
                task.state.as_str()
            ),
        )
    })
}

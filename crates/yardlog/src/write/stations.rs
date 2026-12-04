//! The rules a batch is held to for the fields of an Assembly: each stage of an Assembly belongs
//! to one station of its line and keeps it, a gate is held only by the block its station writes,
//! checks are declared only at Build and QA, a decision of an Assembly says who took it, and an
//! issue stands on a run or a finding that Yard Log holds. A plain Yard Log takes none of them.

use crate::input::{Fault, Input, IssueInput, Request};
use crate::log::YardLog;
use crate::record::body::{Body, Kind, View};
use crate::record::keys::Handle;
use crate::record::line::{BUILD, GateId, Line, PLAN_APPROVED, QA, Station, StationId};

/// The stations whose stages take checks.
const CHECKED: [&str; 2] = [BUILD, QA];

/// The ids of `stations`, as a refusal lists them.
pub(super) fn words(stations: &[Station]) -> String {
    stations
        .iter()
        .map(|station| format!("`{}`", station.id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The faults of one block of a batch for the fields of an Assembly.
pub(super) fn faults(log: &YardLog, inputs: &[Input], input: &Input) -> Vec<Fault> {
    let line = log.assembly().map(|assembly| &assembly.line);
    let mut faults = Vec::new();
    match &input.request {
        Request::Stage(stage) => {
            faults.extend(station(log, line, input, stage.station.as_ref()));
            if !stage.checks.is_empty() {
                faults.extend(checks(log, inputs, input, line));
            }
        }
        Request::Approval(approval) => {
            faults.extend(gate(log, inputs, input, line, approval.gate.as_ref()));
        }
        Request::Plan(plan) => faults.extend(gate(log, inputs, input, line, plan.gate.as_ref())),
        Request::Decision { taken_by, .. } => {
            if line.is_some() && taken_by.is_none() {
                faults.push(Fault::at(
                    input,
                    "takenBy",
                    "a decision of an Assembly says who took it: `agent` or `person`",
                ));
            }
        }
        Request::Question {
            issue: Some(issue), ..
        } => faults.extend(issue_faults(log, inputs, input, line, issue)),
        Request::Task {
            closes: Some(question),
            ..
        } => faults.extend(closes(log, inputs, input, question)),
        _ => {}
    }
    faults
}

/// The station of the stage `id`, as Yard Log or an earlier block of the batch holds it.
pub(super) fn station_of_stage(log: &YardLog, inputs: &[Input], id: &Handle) -> Option<StationId> {
    let written = inputs.iter().find_map(|other| match &other.request {
        Request::Stage(stage) if &other.id == id => Some(stage.station.clone()),
        _ => None,
    });
    let held = || {
        log.find(id).and_then(|block| match &block.current().body {
            Body::Stage(stage) => stage.station.clone(),
            _ => None,
        })
    };
    written.flatten().or_else(held)
}

/// The station of the block `input` writes: its own for a stage, else its stage's.
fn station_of_input(log: &YardLog, inputs: &[Input], input: &Input) -> Option<StationId> {
    match &input.stage {
        Some(stage) => station_of_stage(log, inputs, stage),
        None => station_of_stage(log, inputs, &input.id),
    }
}

fn station(
    log: &YardLog,
    line: Option<&Line>,
    input: &Input,
    station: Option<&StationId>,
) -> Option<Fault> {
    let held = station_of_stage(log, &[], &input.id);
    match (line, station) {
        (None, Some(_)) => Some(Fault::at(
            input,
            "station",
            "only an Assembly's stages have a station, and this Yard Log is plain",
        )),
        (Some(line), Some(station)) if line.station(station).is_none() => Some(Fault::at(
            input,
            "station",
            format!(
                "names no station `{station}` of the line `{}`, whose stations are {}",
                line.name,
                words(&line.stations)
            ),
        )),
        (Some(_), Some(station)) if held.as_ref().is_some_and(|held| held != station) => {
            Some(Fault::at(
                input,
                "station",
                format!(
                    "the stage belongs to the station `{}`, and a stage keeps its station",
                    held.expect("held")
                ),
            ))
        }
        (Some(line), None) if held.is_none() => Some(Fault::at(
            input,
            "station",
            format!(
                "is required: each stage of an Assembly belongs to a station of its line, one \
                 of {}",
                words(&line.stations)
            ),
        )),
        _ => None,
    }
}

fn checks(log: &YardLog, inputs: &[Input], input: &Input, line: Option<&Line>) -> Option<Fault> {
    let taken = CHECKED.map(|id| format!("`{id}`")).join(" and ");
    let station = station_of_input(log, inputs, input);
    match (line, station) {
        (None, _) => Some(Fault::at(
            input,
            "checks",
            "only an Assembly's stages declare checks, and this Yard Log is plain",
        )),
        (Some(_), Some(station)) if CHECKED.contains(&station.as_str()) => None,
        (Some(_), station) => Some(Fault::at(
            input,
            "checks",
            format!(
                "a stage of {} declares checks, and this stage's station is {}",
                taken,
                station.map_or_else(|| "none".to_owned(), |s| format!("`{s}`")),
            ),
        )),
    }
}

fn gate(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    line: Option<&Line>,
    gate: Option<&GateId>,
) -> Option<Fault> {
    let gate = gate?;
    let Some(line) = line else {
        return Some(Fault::at(
            input,
            "gate",
            "only an Assembly's blocks serve a gate, and this Yard Log is plain",
        ));
    };
    let station = station_of_input(log, inputs, input);
    let kind = if gate.as_str() == PLAN_APPROVED {
        Kind::Plan
    } else {
        Kind::Approval
    };
    let holder = line.station_of_gate(gate).map(|(_, station)| &station.id);
    if holder.is_some() && holder == station.as_ref() && input.request.kind() == kind {
        return None;
    }
    let held_by = holder.map_or_else(
        || format!("no station of the line `{}`", line.name),
        |holder| format!("a `{}` of a stage of `{holder}`", kind.as_str()),
    );
    Some(Fault::at(
        input,
        "gate",
        format!(
            "the gate `{gate}` is held only by {held_by}, and this is a `{}` of {}",
            input.request.kind().as_str(),
            station.map_or_else(|| "no station".to_owned(), |s| format!("`{s}`")),
        ),
    ))
}

fn issue_faults(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    line: Option<&Line>,
    issue: &IssueInput,
) -> Vec<Fault> {
    let at_qa = station_of_input(log, inputs, input).is_some_and(|s| s.as_str() == QA);
    if line.is_none() || !at_qa {
        return vec![Fault::at(
            input,
            "issue",
            "only a question of an Assembly's QA raises an issue",
        )];
    }
    let found = match issue {
        IssueInput::Run(run) => log
            .stages
            .iter()
            .any(|file| file.runs.iter().any(|held| held.key == *run))
            .then_some(())
            .ok_or_else(|| format!("names no run {run} of Yard Log")),
        IssueInput::Finding { view, .. } => log
            .find(view)
            .filter(|block| {
                matches!(&block.current().body, Body::Loft(loft) if loft.view == View::Findings)
            })
            .map(|_| ())
            .ok_or_else(|| format!("names no `findings` view `{view}` of Yard Log")),
        IssueInput::Review(_) => Ok(()),
    };
    found
        .err()
        .map(|message| Fault::at(input, "issue", message))
        .into_iter()
        .collect()
}

fn closes(log: &YardLog, inputs: &[Input], input: &Input, question: &Handle) -> Option<Fault> {
    let in_log = log.find(question).is_some_and(
        |block| matches!(&block.current().body, Body::Question(asked) if asked.issue.is_some()),
    );
    let in_batch = inputs.iter().any(|other| {
        &other.id == question && matches!(&other.request, Request::Question { issue: Some(_), .. })
    });
    (!in_log && !in_batch).then(|| {
        Fault::at(
            input,
            "closes",
            format!("names no issue `{question}` of Yard Log"),
        )
    })
}

//! The rules a batch is held to by Yard Log as the batch leaves it: an agent has one stage active;
//! QA starts once no task of Build is left; and a block that serves a gate is sent only where the
//! Assembly comes to that gate and what the gate judges is there, which is the aims with their
//! reasons for intent agreed, the `spec-change` view and the answer for spec approved, the tasks
//! for plan approved, and the passing checks, the proof and no open issue for ship approved.

use crate::actor::act::Agent;
use crate::assembly::base_move;
use crate::assembly::gates::served;
use crate::assembly::{Facts, qa};
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::query::{self, spec_view};
use crate::record::body::{Body, Status};
use crate::record::keys::Handle;
use crate::record::line::{
    BUILD, GateId, INTENT_AGREED, Line, PLAN_APPROVED, QA, SHIP_APPROVED, SPEC_APPROVED, StationId,
};
use crate::write::Context;

/// The faults of a batch in what it leaves Yard Log as, once it brings it from `before` to
/// `next`.
pub(super) fn left(
    (before, next): (&YardLog, &YardLog),
    inputs: &[Input],
    context: &Context,
    facts: &Facts,
) -> Vec<Fault> {
    let mut faults = active_stages(next, &context.agent, inputs);
    faults.extend(unfinished(before, next, inputs));
    if context.send && next.assembly().is_some() {
        faults.extend(inputs.iter().flat_map(|input| {
            (next.find(&input.id).and_then(served))
                .map_or_else(Vec::new, |gate| sent(next, input, gate, facts))
        }));
    }
    faults
}

/// Faults for an agent left with two stages `active`, once a batch is applied: each stage the
/// batch makes `active` names the agent's other active stages, and how to set them aside in
/// the same batch.
fn active_stages(log: &YardLog, agent: &Agent, inputs: &[Input]) -> Vec<Fault> {
    let active: Vec<&Handle> = query::active_stages_of(log, agent)
        .map(|stage| &stage.id)
        .collect();
    if active.len() < 2 {
        return Vec::new();
    }
    inputs
        .iter()
        .filter(|input| active.contains(&&input.id))
        .map(|input| {
            let others: Vec<String> = active
                .iter()
                .filter(|id| ***id != input.id)
                .map(|id| format!("`{id}`"))
                .collect();
            let (stage, verb, its) = if others.len() == 1 {
                ("stage", "is", "its")
            } else {
                ("stages", "are", "their")
            };
            Fault::at(
                input,
                "status",
                format!(
                    "{stage} {} {verb} already active for this agent, which has one stage \
                     active at a time: set {its} status to `done`, `planned` or `dropped` in \
                     the same batch to make `{}` active",
                    others.join(", "),
                    input.id,
                ),
            )
        })
        .collect()
}

/// The ids of the tasks of Build that name the spec nodes they serve and are still open or
/// active. A review and one mirrored from an agent's own list may name none, and such a task is no
/// work of the plan: it holds QA back in no state.
fn planned_work(log: &YardLog) -> Vec<String> {
    (log.blocks())
        .filter(|block| {
            matches!(&block.current().body, Body::Task(task)
                if task.state.is_unfinished() && !task.serves.is_empty())
        })
        .filter(|block| is_at(log.station_of(block.key), BUILD))
        .map(|block| format!("`{}`", block.id))
        .collect()
}

fn is_at(station: Option<&StationId>, id: &str) -> bool {
    station.is_some_and(|station| station.as_str() == id)
}

/// A stage of QA made active from a station before it while a task of Build is left.
fn unfinished(before: &YardLog, next: &YardLog, inputs: &[Input]) -> Option<Fault> {
    let current = before.assembly()?.current()?;
    let starts = inputs.iter().find(|input| {
        matches!(&input.request, Request::Stage(stage) if stage.status == Status::Active)
            && is_at(
                (next.find(&input.id)).and_then(|stage| next.station_of(stage.key)),
                QA,
            )
    })?;
    if current.station.as_str() != BUILD {
        return None;
    }
    let left = planned_work(next);
    (!left.is_empty()).then(|| {
        Fault::at(
            starts,
            "status",
            format!(
                "`{QA}` starts once no task of `{BUILD}` is left: make {} done, or drop it with \
                 its reason",
                left.join(", ")
            ),
        )
    })
}

/// The faults of `input`, sent for the person to decide `gate`.
fn sent(next: &YardLog, input: &Input, gate: &GateId, facts: &Facts) -> Vec<Fault> {
    if let Some(fault) = out_of_turn(next, input, gate) {
        return vec![fault];
    }
    match gate.as_str() {
        INTENT_AGREED => super::intent::lacking(next, input),
        SPEC_APPROVED => (unviewed(next, input, facts).into_iter())
            .chain(super::answer::lacking(next, input))
            .chain(super::sub_assemblies::unmeasured(next, input))
            .collect(),
        PLAN_APPROVED => (untasked(next, input).into_iter())
            .chain(super::sub_assemblies::unworked(next, input))
            .collect(),
        SHIP_APPROVED => held_back(next, input, facts),
        _ => Vec::new(),
    }
}

/// The place in `line` of the first station that comes to the gate of the station at `at`: that
/// station, or the one before it where no gate ends that one and this gate opens the next.
fn comes_at(line: &Line, at: usize) -> usize {
    match at.checked_sub(1) {
        Some(before) if line.opening_gate(at).is_some() && line.ending_gate(before).is_none() => {
            before
        }
        _ => at,
    }
}

/// A block sent while the Assembly stands at a station that does not come to its gate.
fn out_of_turn(next: &YardLog, input: &Input, gate: &GateId) -> Option<Fault> {
    let assembly = next.assembly()?;
    let line = &assembly.line;
    let here = &assembly.current()?.station;
    let (stands, _) = line.station(here)?;
    let (at, own) = line.station_of_gate(gate)?;
    let first = comes_at(line, at);
    let message = if stands < first {
        format!(
            "the Assembly is at `{here}`, which does not come to the gate `{gate}`: send the \
             block once the Assembly is at `{}`",
            line.stations[first].id
        )
    } else if stands > at {
        format!(
            "the Assembly is at `{here}` and has left `{}`: the gate `{gate}` is decided again \
             once the person sends the Assembly back there",
            own.id
        )
    } else {
        return None;
    };
    Some(Fault::at(input, "gate", message))
}

/// An approval serving spec approved with no `spec-change` view of the tree's state root placed
/// before it in its stage: the view is the Assembly's spec diff, so it is recorded first.
fn unviewed(next: &YardLog, input: &Input, facts: &Facts) -> Option<Fault> {
    let block = next.find(&input.id)?;
    let viewed =
        spec_view(next, block.key).and_then(|(_, recorded)| recorded.state_root.as_deref());
    let root = facts.state_root.as_deref();
    (root.is_none() || viewed != root).then(|| {
        Fault::at(
            input,
            "gate",
            "an approval serving `spec-approved` follows a `spec-change` view of the \
             specification as it now stands: record that view in its stage before it, then send \
             the approval",
        )
    })
}

/// A plan serving plan approved with no task of Build to carry it out.
fn untasked(next: &YardLog, input: &Input) -> Option<Fault> {
    planned_work(next).is_empty().then(|| {
        Fault::at(
            input,
            "gate",
            format!(
                "the plan is sent with its tasks, and `{BUILD}` holds none that is open: write \
                 each in the same batch, naming the spec nodes it serves in its `serves`"
            ),
        )
    })
}

/// A ship request sent while QA has not shown the work ready: it declares no check, a check it
/// declares has no passing last run in its last cycle since the latest rebase, an interrupted or
/// running one counting as failed, that cycle holds no `trace` view, or an issue of it is open.
/// Each names what holds it back.
fn held_back(next: &YardLog, input: &Input, facts: &Facts) -> Vec<Fault> {
    let mut held: Vec<String> = Vec::new();
    if qa::declared(next).is_empty() {
        held.push(format!(
            "`{QA}` declares no check: list in the stage's `checks` each command the work must \
             pass, run it until it passes, then send the ship request"
        ));
    }
    let from = base_move::runs_from(next, &facts.base);
    held.extend(qa::unpassed_from(next, from).into_iter().map(|check| {
        format!(
            "the check `{check}` declared at QA has no passing last run in this visit to it: run it \
             until it passes, in a `{QA}` stage whose `checks` list it, then send the ship \
             request. A run is recorded where the shell command runs the check as declared, in \
             the foreground and last, and through a pipe only after `set -o pipefail`"
        )
    }));
    if qa::proof(next).is_none() {
        held.push(format!(
            "the proof of the criteria is missing: record a `trace` view in the `{QA}` stage in \
             this visit to it, then send the ship request"
        ));
    }
    held.extend(qa::open_issues(next).into_iter().map(|issue| {
        format!(
            "the issue `{}` is open: close it, or have the person send it to an earlier station, \
             then send the ship request",
            issue.id
        )
    }));
    (held.into_iter())
        .map(|message| Fault::at(input, "gate", message))
        .collect()
}

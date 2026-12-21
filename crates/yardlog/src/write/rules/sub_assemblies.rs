//! The rules the split of a main Assembly holds a batch to (the Feature "Split the work into
//! sub-assemblies"): a task names in `subAssembly` a sub-assembly of the split that no other task
//! names, and serves each node of its part once the spec diff is approved; the approval of the
//! spec diff gives each sub-assembly a part its own tests can measure; and the plan names each
//! sub-assembly in a task of Build.

use std::collections::{BTreeMap, BTreeSet};

use super::intent::named;
use crate::assembly::answered::{self, Touched};
use crate::assembly::{gates, parts};
use crate::input::{Fault, Input, Request};
use crate::log::{Block, YardLog};
use crate::query::spec_view;
use crate::record::body::{Body, SubAssembly, Task};
use crate::record::intent::SubPlan;
use crate::record::keys::Handle;
use crate::record::line::BUILD;

/// The split of the Assembly whose Yard Log is `log`, by its agreed intent; none where it is not
/// split, no intent is agreed or the Yard Log is not an Assembly's.
fn split(log: &YardLog) -> &[SubPlan] {
    match gates::intent(log).map(|(_, version)| &version.body) {
        Some(Body::Approval(approval)) => &approval.intent.split,
        _ => &[],
    }
}

/// The sub-assembly `number` of `split`, where it holds one.
fn planned(split: &[SubPlan], number: u32) -> Option<&SubPlan> {
    (1..)
        .zip(split)
        .find_map(|(at, planned): (u32, _)| (at == number).then_some(planned))
}

/// The task `block` holds, with the sub-assembly it names, where it names one.
fn naming(block: &Block) -> Option<(&Task, &SubAssembly)> {
    match &block.current().body {
        Body::Task(task) => task.sub_assembly.as_ref().map(|sub| (task, sub)),
        _ => None,
    }
}

/// The id of the task that names each sub-assembly first, as a batch leaves Yard Log `next` from
/// `before`: a task Yard Log held before the batch comes before one the batch adds, and one the
/// batch adds before those it adds after it.
fn first_named<'a>(
    before: &YardLog,
    next: &'a YardLog,
    inputs: &[Input],
) -> BTreeMap<u32, &'a Handle> {
    let held = (next.blocks()).filter(|block| before.find(&block.id).is_some());
    let added = (inputs.iter())
        .filter(|input| before.find(&input.id).is_none())
        .filter_map(|input| next.find(&input.id));
    let mut first = BTreeMap::new();
    for (block, sub) in held.chain(added).filter_map(|b| Some((b, naming(b)?.1))) {
        first.entry(sub.number).or_insert(&block.id);
    }
    first
}

/// The faults of each task a batch writes that names a sub-assembly, as the batch leaves Yard
/// Log `next` from `before`: one of an Assembly that is not split, one naming no sub-assembly of
/// the split or one another task names first, and an open or active one that leaves a node of
/// its sub-assembly's part out of what it serves.
pub(super) fn tasks(before: &YardLog, next: &YardLog, inputs: &[Input]) -> Vec<Fault> {
    let split = split(next);
    let first = first_named(before, next, inputs);
    let written = (inputs.iter())
        .filter(|input| matches!(input.request, Request::Task { .. }))
        .filter_map(|input| Some((input, naming(next.find(&input.id)?)?)));
    let mut faults = Vec::new();
    for (input, (task, sub)) in written {
        let number = sub.number;
        let Some(planned) = planned(split, number) else {
            faults.push(Fault::at(input, "subAssembly", unknown(number, split)));
            continue;
        };
        let who = named(number, planned);
        if let Some(holder) = first.get(&number).filter(|holder| ***holder != input.id) {
            faults.push(Fault::at(
                input,
                "subAssembly",
                format!(
                    "names {who}, which the task `{holder}` names already: one task of `{BUILD}` \
                     works each sub-assembly"
                ),
            ));
        }
        let unserved = if task.state.is_unfinished() {
            parts::unserved(next, number, &task.serves)
        } else {
            Vec::new()
        };
        if !unserved.is_empty() {
            faults.push(Fault::at(input, "serves", left_out(&who, &unserved)));
        }
    }
    faults
}

/// Why a task's `subAssembly` naming `number` is refused, by the split `split`.
fn unknown(number: u32, split: &[SubPlan]) -> String {
    let held = match split.len() {
        0 => {
            return format!(
                "names the sub-assembly {number}, and no agreed intent holds a split: only a task \
                 of a main Assembly, one whose agreed intent holds a split, names the \
                 sub-assembly that works it, so leave `subAssembly` out"
            );
        }
        1 => "the split holds the sub-assembly 1 alone".to_owned(),
        count => format!("the split holds the sub-assemblies 1 to {count}"),
    };
    format!("names the sub-assembly {number}, which the split does not hold: {held}")
}

fn left_out(who: &str, nodes: &[Touched<'_>]) -> String {
    let nodes: Vec<String> = (nodes.iter())
        .map(|node| format!("{} `{}` \"{}\"", node.kind, node.key, node.name))
        .collect();
    format!(
        "leaves out nodes of the part of {who}: {}. A task of a sub-assembly serves each node of \
         its part: name each in `serves`, or a node above it",
        nodes.join("; ")
    )
}

/// A sub-assembly of the split, not dropped, whose part of the spec diff the approval `input`
/// sends holds no criterion that the spec diff adds or changes, as the batch leaves Yard Log
/// `next`.
pub(super) fn unmeasured(next: &YardLog, input: &Input) -> Vec<Fault> {
    let Some(block) = next.find(&input.id) else {
        return Vec::new();
    };
    let (Some(intent), Body::Approval(approval)) = (answered::asked(next), &block.current().body)
    else {
        return Vec::new();
    };
    let report = spec_view(next, block.key).and_then(|(view, _)| parts::report(view));
    let Some(report) = report.filter(|_| !intent.split.is_empty()) else {
        return Vec::new();
    };
    let dropped = parts::dropped(next);
    let parts = parts::of(
        report,
        &approval.answer,
        &intent.split,
        &dropped,
        &BTreeSet::new(),
    );
    (parts.subs.iter().zip(&intent.split))
        .filter(|(part, _)| !part.dropped && !part.is_measured())
        .map(|(part, planned)| {
            Fault::at(
                input,
                "answers",
                format!(
                    "{} holds in its part no criterion that the spec diff adds or changes, and a \
                     sub-assembly delivers a part its own tests can measure: name under its aims \
                     a criterion the spec diff adds or changes, or a node above one",
                    named(part.number, planned)
                ),
            )
        })
        .collect()
}

/// Each sub-assembly of the split that no task of Build names, as the batch that sends the plan
/// `input` leaves Yard Log `next`; a dropped task still names its sub-assembly.
pub(super) fn unworked(next: &YardLog, input: &Input) -> Vec<Fault> {
    let worked: BTreeSet<u32> = (next.blocks())
        .filter(|block| (next.station_of(block.key)).is_some_and(|at| at.as_str() == BUILD))
        .filter_map(|block| Some(naming(block)?.1.number))
        .collect();
    (1..)
        .zip(split(next))
        .filter(|(number, _)| !worked.contains(number))
        .map(|(number, planned): (u32, _)| {
            Fault::at(
                input,
                "gate",
                format!(
                    "{} has no task of `{BUILD}` that names it in `subAssembly`: the plan holds one \
                     task for each sub-assembly of the split, naming its number",
                    named(number, planned)
                ),
            )
        })
        .collect()
}

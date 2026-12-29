//! The rules the split of a main Assembly holds a batch to (the Feature "Split the work into
//! sub-assemblies"): a task names in `subAssembly` a sub-assembly of the split that no other task
//! names, keeps naming it once it has started, and serves each node of its part once the spec
//! diff is approved; the approval of the spec diff gives each sub-assembly a part its own tests
//! can measure; and the plan names each sub-assembly in a task of Build.

use std::collections::{BTreeMap, BTreeSet};

use crate::assembly::answered::{self, Touched, sub_in_words};
use crate::assembly::{gates, parts};
use crate::input::{Fault, Input, Request};
use crate::log::{Block, YardLog};
use crate::query::spec_view;
use crate::record::body::{Body, SubAssembly, Task};
use crate::record::intent::SubPlan;
use crate::record::keys::Handle;
use crate::record::line::BUILD;

/// The task `block` holds, with the sub-assembly it names, where it names one.
fn naming(block: &Block) -> Option<(&Task, &SubAssembly)> {
    match &block.current().body {
        Body::Task(task) => task.sub_assembly.as_ref().map(|sub| (task, sub)),
        _ => None,
    }
}

/// The id of the task that names each sub-assembly first, as a batch leaves Yard Log `next` from
/// `before`. A task that named it before the batch, and names it still, comes first, whatever
/// the place of the others; then a task Yard Log held before the batch comes before one the batch
/// adds, and one the batch adds before those it adds after it. So a task written again to name a
/// sub-assembly another task names is the second, wherever it stands.
fn first_named<'a>(
    before: &YardLog,
    next: &'a YardLog,
    inputs: &[Input],
) -> BTreeMap<u32, &'a Handle> {
    let was_held: BTreeSet<&Handle> = before.blocks().map(|block| &block.id).collect();
    let held = (next.blocks()).filter(|block| was_held.contains(&block.id));
    let added = (inputs.iter())
        .filter(|input| !was_held.contains(&input.id))
        .filter_map(|input| next.find(&input.id));
    let named_before = |block: &Block, number: u32| {
        (before.find(&block.id).and_then(naming)).is_some_and(|(_, sub)| sub.number == number)
    };
    let (kept, newly): (Vec<_>, Vec<_>) = (held.chain(added))
        .filter_map(|block| Some((block, naming(block)?.1.number)))
        .partition(|(block, number)| named_before(block, *number));
    let mut first = BTreeMap::new();
    for (block, number) in kept.into_iter().chain(newly) {
        first.entry(number).or_insert(&block.id);
    }
    first
}

/// The fault of the task `input` writes where the sub-assembly it named has started and the task
/// no longer names it, as the batch leaves Yard Log `next` from `before`: a task keeps the
/// sub-assembly that started for it, since that sub-assembly's Yard Log names the task.
fn restarted(before: &YardLog, next: &YardLog, input: &Input) -> Option<Fault> {
    let (_, held) = before.find(&input.id).and_then(naming)?;
    let started = held.started.as_ref()?;
    let now = next
        .find(&input.id)
        .and_then(naming)
        .map(|(_, sub)| sub.number);
    if now == Some(held.number) {
        return None;
    }
    let planned = gates::agreed(before).and_then(|intent| answered::sub(intent, held.number));
    let who = planned.map_or_else(
        || format!("the sub-assembly {}", held.number),
        |planned| sub_in_words(held.number, planned),
    );
    Some(Fault::at(
        input,
        "subAssembly",
        format!(
            "is written for {who}, which started on `{}` as {}: a task keeps the sub-assembly \
             that started for it, whose Yard Log names the task, so `subAssembly` stays {}",
            started.branch, started.key, held.number
        ),
    ))
}

/// The faults of each task a batch writes that names a sub-assembly, as the batch leaves Yard
/// Log `next` from `before`: one whose sub-assembly started and that names another or none, one
/// of an Assembly that is not split, one naming no sub-assembly of the split or one another task
/// names first, and an open or active one that leaves a node of its sub-assembly's part out of
/// what it serves.
pub(super) fn tasks(before: &YardLog, next: &YardLog, inputs: &[Input]) -> Vec<Fault> {
    let tasks = (inputs.iter()).filter(|input| matches!(input.request, Request::Task { .. }));
    let mut faults: Vec<Fault> = (tasks.clone())
        .filter_map(|input| restarted(before, next, input))
        .collect();
    let written: Vec<_> = tasks
        .filter_map(|input| Some((input, naming(next.find(&input.id)?)?)))
        .collect();
    if written.is_empty() {
        return faults;
    }
    let agreed = gates::agreed(next);
    let first = first_named(before, next, inputs);
    for (input, (task, sub)) in written {
        let number = sub.number;
        let Some(planned) = agreed.and_then(|intent| answered::sub(intent, number)) else {
            let split = agreed.map_or(&[][..], |intent| &intent.split[..]);
            faults.push(Fault::at(input, "subAssembly", unknown(number, split)));
            continue;
        };
        let who = sub_in_words(number, planned);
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
    let report = spec_view(next, block.key).and_then(|(view, _)| parts::report(view.current()));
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
                    sub_in_words(part.number, planned)
                ),
            )
        })
        .collect()
}

/// Each sub-assembly of the split that no task of Build names, as the batch that sends the plan
/// `input` leaves Yard Log `next`; a dropped task still names its sub-assembly.
pub(super) fn unworked(next: &YardLog, input: &Input) -> Vec<Fault> {
    let Some(agreed) = gates::agreed(next).filter(|intent| !intent.split.is_empty()) else {
        return Vec::new();
    };
    let worked: BTreeSet<u32> = (next.blocks())
        .filter_map(|block| Some((block, naming(block)?.1.number)))
        .filter(|(block, _)| (next.station_of(block.key)).is_some_and(|at| at.as_str() == BUILD))
        .map(|(_, number)| number)
        .collect();
    answered::subs(agreed)
        .filter(|(number, _)| !worked.contains(number))
        .map(|(number, planned)| {
            Fault::at(
                input,
                "gate",
                format!(
                    "{} has no task of `{BUILD}` that names it in `subAssembly`: the plan holds one \
                     task for each sub-assembly of the split, naming its number",
                    sub_in_words(number, planned)
                ),
            )
        })
        .collect()
}

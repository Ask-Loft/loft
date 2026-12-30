//! The rules a batch is held to that need Yard Log: what an id may become, where a new block
//! goes, what a decision may name, and which blocks may change at all. Each other subject has its
//! own module: the fields of an Assembly, what its blocks are refused without, what its intent
//! and its spec diff's answer hold, what its line lets move, who may work a task, what a main
//! Assembly's split asks of its tasks and of the gaps its sub-assemblies raise, what its base holds
//! back, and what Yard Log may be left as.

mod answer;
mod assignment;
mod base_move;
mod gaps;
mod gated;
mod intent;
mod required;
mod resulting;
mod stations;
mod sub_assemblies;

use std::collections::BTreeMap;

use super::{Context, Facts, Refusal};
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::query;
use crate::record::body::Kind;
use crate::record::keys::{BlockKey, Handle};

pub(super) use gated::place;
pub(super) use stations::words;

/// The faults of a batch in what it leaves Yard Log as, once it brings it from `before` to
/// `next`: what Yard Log may be left as, what a main Assembly's split asks of the tasks it
/// writes, and what the Assembly's base holds back.
pub(super) fn left(
    (before, next): (&YardLog, &YardLog),
    inputs: &[Input],
    context: &Context,
    facts: &Facts,
) -> Vec<Fault> {
    let mut faults = resulting::left((before, next), inputs, context, facts);
    faults.extend(sub_assemblies::tasks(before, next, inputs));
    faults.extend(base_move::held((before, next), inputs, context, facts));
    faults
}

/// The faults of a batch in what each of its blocks asks of Yard Log as it stands.
pub(super) fn asked(log: &YardLog, inputs: &[Input], facts: &Facts) -> Vec<Fault> {
    inputs
        .iter()
        .flat_map(|input| faults(log, inputs, input, facts))
        .collect()
}

/// The faults of a batch in who works its tasks.
pub(super) fn assigned(log: &YardLog, inputs: &[Input], context: &Context) -> Vec<Fault> {
    inputs
        .iter()
        .flat_map(|input| assignment::faults(log, inputs, input, context))
        .collect()
}

/// The faults of one block of a batch.
fn faults(log: &YardLog, inputs: &[Input], input: &Input, facts: &Facts) -> Vec<Fault> {
    match log.find(&input.id) {
        Some(_) => rewrite(log, input),
        None => placement(log, inputs, input),
    }
    .into_iter()
    .chain(decision(log, inputs, input))
    .chain(stations::faults(log, inputs, input))
    .chain(required::faults(log, inputs, input, facts))
    .chain(gated::faults(log, inputs, input))
    .chain(approved(log, input))
    .chain(base_move::asked(log, input, facts))
    .chain(gaps::asked(log, input, facts))
    .collect()
}

/// The faults of an approval in the fields of the document it sends the person.
fn approved(log: &YardLog, input: &Input) -> Vec<Fault> {
    match &input.request {
        Request::Approval(approval) => {
            let mut faults = intent::faults(log, input, approval);
            faults.extend(answer::faults(log, input, approval));
            faults
        }
        _ => Vec::new(),
    }
}

/// A block written again keeps its kind and its stage, and a `loft` block is never written
/// again.
fn rewrite(log: &YardLog, input: &Input) -> Vec<Fault> {
    let block = log.find(&input.id).expect("the caller found it");
    let kind = input.request.kind();
    if block.kind != kind {
        return vec![Fault::at(
            input,
            "kind",
            format!(
                "`{}` is a `{}` block, and a block keeps its kind",
                input.id,
                block.kind.as_str()
            ),
        )];
    }
    if kind == Kind::Loft {
        return vec![Fault::at(
            input,
            "id",
            "a `loft` block keeps the report it recorded; record a later report as a new block",
        )];
    }
    let (file, _) = log.block(block.key).expect("the block is held");
    match &input.stage {
        Some(stage) if *stage != file.stage.id => vec![Fault::at(
            input,
            "stage",
            format!(
                "the block is held by stage `{}`, and a block keeps its stage",
                file.stage.id
            ),
        )],
        _ => Vec::new(),
    }
}

/// A new block names a stage of Yard Log or one written earlier in the batch, since a batch is
/// applied in order, and goes after a block of that stage.
fn placement(log: &YardLog, inputs: &[Input], input: &Input) -> Vec<Fault> {
    let earlier = || inputs.iter().take_while(|other| other.id != input.id);
    let is_stage = |id: &Handle| {
        log.find(id).is_some_and(|block| block.kind == Kind::Stage)
            || earlier().any(|other| &other.id == id && other.request.kind() == Kind::Stage)
    };
    let Some(stage) = &input.stage else {
        let placed = |after: &Handle| {
            log.find(after)
                .is_some_and(|block| block.kind == Kind::Stage)
                || earlier().any(|other| &other.id == after && other.request.kind() == Kind::Stage)
        };
        return match &input.after {
            Some(after) if !placed(after) => {
                vec![Fault::at(
                    input,
                    "after",
                    format!("names no stage `{after}` of Yard Log"),
                )]
            }
            _ => Vec::new(),
        };
    };
    if !is_stage(stage) {
        return vec![Fault::at(
            input,
            "stage",
            format!("names no stage `{stage}` of Yard Log"),
        )];
    }
    let held_by_stage = |after: &Handle| {
        let held = log.find(after).and_then(|block| log.block(block.key));
        held.is_some_and(|(file, block)| &file.stage.id == stage && block.kind != Kind::Stage)
            || earlier().any(|other| &other.id == after && other.stage.as_ref() == Some(stage))
    };
    match &input.after {
        Some(after) if !held_by_stage(after) => vec![Fault::at(
            input,
            "after",
            format!("names no block `{after}` of stage `{stage}`"),
        )],
        _ => Vec::new(),
    }
}

/// A decision names a question of Yard Log or of the batch.
fn decision(log: &YardLog, inputs: &[Input], input: &Input) -> Option<Fault> {
    let Request::Decision {
        question: Some(question),
        ..
    } = &input.request
    else {
        return None;
    };
    let known = log
        .find(question)
        .is_some_and(|block| block.kind == Kind::Question)
        || inputs
            .iter()
            .any(|other| &other.id == question && other.request.kind() == Kind::Question);
    (!known).then(|| {
        Fault::at(
            input,
            "question",
            format!("names no question `{question}` of Yard Log"),
        )
    })
}

/// Refuses a batch that writes again a block an open submission holds.
pub(super) fn held(log: &YardLog, existing: &BTreeMap<Handle, BlockKey>) -> Result<(), Refusal> {
    for (id, key) in existing {
        if let Some(submission) = query::open_holder(log, *key).map(|submission| submission.key) {
            return Err(Refusal::Held {
                block: id.clone(),
                submission,
            });
        }
    }
    Ok(())
}

/// Refuses a batch that writes again a block changed after the revision the batch is based on.
pub(super) fn stale(
    log: &YardLog,
    base: u64,
    existing: &BTreeMap<Handle, BlockKey>,
) -> Result<(), Refusal> {
    let changed: Vec<BlockKey> = existing
        .values()
        .filter(|key| {
            log.block(**key)
                .is_some_and(|(_, block)| block.reached() > base)
        })
        .copied()
        .collect();
    if changed.is_empty() {
        Ok(())
    } else {
        Err(Refusal::Stale {
            base,
            revision: log.root.revision,
            blocks: changed,
        })
    }
}

//! A wave's parent in `loft yard write` (the Feature "Nest a branch under a stage"): the write that
//! opens a wave's Yard Log with `--parent <branch>:<stage id>` records the parent's Yard Log and
//! its stage, and every write to a wave's Yard Log is refused where it adds the stage of the
//! parent that opened the wave.

use yardlog::input::{Input, Request};
use yardlog::log::Parent;
use yardlog::{Handle, YardLog};
use yardlog_store::Held;

use crate::yard::args::ParentArg;
use crate::yard::branch::{Branch, log_of};
use crate::yard::failure::{self, Failure};

/// The kind of every refusal this module makes.
const KIND: &str = "parent";

/// The parent the write records as it opens Yard Log, where `--parent` names one; refuses the
/// write where `--parent` is given to open Yard Log, names a branch whose Yard Log is not found or
/// is closed or holds no such stage, or where the batch adds the parent's stage that opened the
/// wave.
pub(super) fn screen(
    branch: &Branch,
    held: &Held,
    named: Option<&ParentArg>,
    inputs: &[Input],
) -> Result<Option<Parent>, Failure> {
    let refuse = |message: String| branch.refused(held, vec![failure::error(KIND, &message)]);
    let log = log_of(held);
    if let Some(named) = named {
        if log.is_some() {
            return Err(refuse(format!(
                "Yard Log of `{}` is already open: `--parent` names a wave's parent only as the write opens its Yard Log",
                branch.store.branch()
            )));
        }
        let Some(parent) = found(branch, &named.branch)? else {
            return Err(refuse(format!(
                "no Yard Log of `{}` is found, in the worktree on that branch or under `.yard/{}/`",
                named.branch, named.branch
            )));
        };
        if parent.is_closed() {
            return Err(refuse(format!("Yard Log of `{}` is closed", named.branch)));
        }
        let Some(stage) = parent.root.stages.iter().find(|e| e.id == named.stage) else {
            return Err(refuse(format!(
                "Yard Log of `{}` holds no stage `{}`",
                named.branch, named.stage
            )));
        };
        if adds_stage(None, inputs, &named.stage) {
            return Err(refuse(belongs(&named.stage, &named.branch)));
        }
        return Ok(Some(Parent {
            key: parent.root.key,
            opened_by: stage.key,
        }));
    }
    let Some(log) = log else {
        return Ok(None);
    };
    let Some(link) = log.root.parent else {
        return Ok(None);
    };
    // The parent is looked for only where the batch adds a stage at all.
    if !inputs
        .iter()
        .any(|input| adds_stage(Some(log), std::slice::from_ref(input), &input.id))
    {
        return Ok(None);
    }
    let base = log.root.base.clone();
    let opened_by = found(branch, &base)?
        .filter(|parent| parent.root.key == link.key)
        .and_then(|parent| {
            let entry = parent
                .root
                .stages
                .iter()
                .find(|e| e.key == link.opened_by)?;
            Some(entry.id.clone())
        });
    match opened_by {
        Some(id) if adds_stage(Some(log), inputs, &id) => Err(refuse(belongs(&id, &base))),
        _ => Ok(None),
    }
}

/// The parent's Yard Log, of `branch`, where the machine holds one.
fn found(branch: &Branch, parent: &str) -> Result<Option<YardLog>, Failure> {
    Ok(branch.store.parent_log(&branch.git, parent)?)
}

/// Whether `inputs` add a stage of the id `id` that `current` does not hold.
fn adds_stage(current: Option<&YardLog>, inputs: &[Input], id: &Handle) -> bool {
    inputs.iter().any(|input| {
        matches!(input.request, Request::Stage(_))
            && input.id == *id
            && current.is_none_or(|log| log.find(id).is_none())
    })
}

fn belongs(stage: &Handle, parent: &str) -> String {
    format!(
        "stage `{stage}` belongs to the Yard Log of `{parent}`, whose stage for this wave it is; write this wave's own stages here"
    )
}

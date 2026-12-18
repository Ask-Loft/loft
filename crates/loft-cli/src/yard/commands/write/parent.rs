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
/// write where `--parent` names a branch whose Yard Log is not found, cannot be read, is newer,
/// closed or holds no such stage, or where the batch adds the parent's stage that opened the
/// wave. A `--parent` given to an open Yard Log is refused under the branch's lock, by
/// [`already_open`], whether it was open as the write began or another write opened it since.
pub(super) fn screen(
    branch: &Branch,
    held: &Held,
    named: Option<&ParentArg>,
    inputs: &[Input],
) -> Result<Option<Parent>, Failure> {
    let refuse = |message: String| branch.refused(held, vec![failure::error(KIND, &message)]);
    let log = log_of(held);
    let added = added_stages(log, inputs);
    if let Some(named) = named {
        if log.is_some() {
            return Ok(None);
        }
        if added.contains(&&named.stage) {
            return Err(refuse(belongs(&named.stage, &named.branch)));
        }
        let parent = match branch.store.parent_root(&branch.git, &named.branch) {
            Ok(Some(Ok(root))) => root,
            Ok(None) => {
                return Err(refuse(format!(
                    "no Yard Log of `{}` is found, in the worktree on that branch or under `.yard/{}/`",
                    named.branch, named.branch
                )));
            }
            Ok(Some(Err(format))) => {
                return Err(refuse(format!(
                    "Yard Log of `{}` is `{format}`, newer than this `loft` reads",
                    named.branch
                )));
            }
            Err(error) => {
                return Err(refuse(format!(
                    "Yard Log of `{}` cannot be read: {error}",
                    named.branch
                )));
            }
        };
        if parent.closed.is_some() {
            return Err(refuse(format!("Yard Log of `{}` is closed", named.branch)));
        }
        let Some(stage) = parent.stages.iter().find(|e| e.id == named.stage) else {
            return Err(refuse(format!(
                "Yard Log of `{}` holds no stage `{}`",
                named.branch, named.stage
            )));
        };
        return Ok(Some(Parent {
            key: parent.key,
            opened_by: stage.key,
        }));
    }
    // The parent is looked for only where the batch adds a stage to a wave's Yard Log.
    let Some((log, link)) = log.and_then(|log| Some((log, log.root.parent?))) else {
        return Ok(None);
    };
    if added.is_empty() {
        return Ok(None);
    }
    let base = &log.root.base;
    // A parent's Yard Log that cannot be read is taken as not found.
    let opened_by = branch
        .store
        .parent_root(&branch.git, base)
        .ok()
        .flatten()
        .and_then(Result::ok)
        .filter(|parent| parent.key == link.key)
        .and_then(|parent| parent.stages.into_iter().find(|e| e.key == link.opened_by));
    match opened_by {
        Some(stage) if added.contains(&&stage.id) => Err(refuse(belongs(&stage.id, base))),
        _ => Ok(None),
    }
}

/// The refusal of a write given `--parent` to Yard Log open at `revision` as the write is applied.
pub(super) fn already_open(branch: &Branch, revision: u64) -> Failure {
    let message = format!(
        "Yard Log of `{}` is already open: `--parent` names a wave's parent only as the write opens its Yard Log",
        branch.store.branch()
    );
    Failure::Refused {
        fields: branch.fields(revision),
        errors: vec![failure::error(KIND, &message)],
    }
}

/// The ids of the stages `inputs` add that `current` does not hold.
fn added_stages<'a>(current: Option<&YardLog>, inputs: &'a [Input]) -> Vec<&'a Handle> {
    inputs
        .iter()
        .filter(|input| matches!(input.request, Request::Stage(_)))
        .filter(|input| current.is_none_or(|log| log.find(&input.id).is_none()))
        .map(|input| &input.id)
        .collect()
}

fn belongs(stage: &Handle, parent: &str) -> String {
    format!(
        "stage `{stage}` belongs to the Yard Log of `{parent}`, whose stage for this wave it is; write this wave's own stages here"
    )
}

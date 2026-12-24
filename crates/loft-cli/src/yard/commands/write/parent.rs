//! A wave's parent in `loft yard write` (the Feature "Nest a branch under a stage"): a write given
//! `--parent <branch>:<stage id>` records the parent's Yard Log and its stage, as it opens a wave's
//! Yard Log or in an open one that names no parent and whose base branch is the parent's; and every
//! write to a wave's Yard Log is refused where it adds the stage of the parent that opened the
//! wave. Both are settled under the branch's lock, by Yard Log as the lock finds it, so that no
//! write opened meanwhile slips between a look and the write.

use yardlog::input::{Input, Request};
use yardlog::log::Parent;
use yardlog::{Handle, YardLog};

use crate::yard::args::ParentArg;
use crate::yard::branch::Branch;
use crate::yard::failure::{self, Failure};

/// The kind of every refusal this module makes.
const KIND: &str = "parent";

/// The parent the write records, where `--parent` names one, by `current`, Yard Log as the branch's
/// lock finds it. Refuses a `--parent` given to an open Yard Log that names a parent already or
/// records another base branch than the parent's, which no write changes, or naming a branch whose
/// Yard Log is not found, cannot be read, is newer, closed (by its agent or by the merge) or holds
/// no such stage, and a write that adds the parent's stage that opened the wave.
pub(super) fn settle(
    branch: &Branch,
    named: Option<&ParentArg>,
    inputs: &[Input],
    current: Option<&YardLog>,
) -> Result<Option<Parent>, Failure> {
    let refuse = |message: String| Failure::Refused {
        fields: branch.fields(current.map_or(0, |log| log.root.revision)),
        errors: vec![failure::error(KIND, &message)],
    };
    let added = added_stages(current, inputs);
    let Some(named) = named else {
        return match current.and_then(|log| parent_stage_added(branch, log, &added)) {
            Some(message) => Err(refuse(message)),
            None => Ok(None),
        };
    };
    if let Some(log) = current {
        may_name(log, branch.store.branch(), &named.branch).map_err(refuse)?;
    }
    if added.contains(&&named.stage) {
        return Err(refuse(belongs(&named.stage, &named.branch)));
    }
    parent_of(branch, named).map(Some).map_err(refuse)
}

/// Whether `log`, the open Yard Log of `wave`, may name the Yard Log of `parent` as its parent's,
/// or why not.
fn may_name(log: &YardLog, wave: &str, parent: &str) -> Result<(), String> {
    if log.root.parent.is_some() {
        return Err(format!(
            "Yard Log of `{wave}` names a parent already: a wave's parent is recorded once"
        ));
    }
    let base = &log.root.base;
    if base != parent {
        return Err(format!(
            "Yard Log of `{wave}` is open with the base branch `{base}`, not the parent's branch `{parent}`: the base is recorded once, as Yard Log opens, and no later write changes it"
        ));
    }
    Ok(())
}

/// The base branch of Yard Log a write opens: the parent's branch where it opens a wave's, whatever
/// Yard Log the write found before the lock; else `base`.
pub(super) fn base_opened<'a>(
    parent: Option<Parent>,
    named: Option<&'a ParentArg>,
    base: &'a str,
) -> &'a str {
    parent
        .and(named)
        .map_or(base, |named| named.branch.as_str())
}

/// The parent `named` names, or why it names none.
fn parent_of(branch: &Branch, named: &ParentArg) -> Result<Parent, String> {
    let parent = match branch.store.parent_root(&branch.git, &named.branch) {
        Ok(Some(Ok(root))) => root,
        Ok(None) => {
            return Err(format!(
                "no Yard Log of `{}` is found, in the worktree on that branch or under `.yard/{}/`",
                named.branch, named.branch
            ));
        }
        Ok(Some(Err(format))) => {
            return Err(format!(
                "Yard Log of `{}` is `{format}`, newer than this `loft` reads",
                named.branch
            ));
        }
        Err(error) => {
            return Err(format!(
                "Yard Log of `{}` cannot be read: {error}",
                named.branch
            ));
        }
    };
    if parent.closed.is_some() {
        return Err(format!("Yard Log of `{}` is closed", named.branch));
    }
    match branch.merged_into(&named.branch, &parent.base) {
        Ok(false) => {}
        Ok(true) => {
            return Err(format!(
                "Yard Log of `{}` is closed by the merge: its base branch `{}` holds it",
                named.branch, parent.base
            ));
        }
        Err(error) => {
            return Err(format!(
                "Yard Log of `{}` cannot be read: {error}",
                named.branch
            ));
        }
    }
    let stage = parent
        .stages
        .iter()
        .find(|e| e.id == named.stage)
        .ok_or_else(|| {
            format!(
                "Yard Log of `{}` holds no stage `{}`",
                named.branch, named.stage
            )
        })?;
    Ok(Parent {
        key: parent.key,
        opened_by: stage.key,
    })
}

/// Why `added`, the stages a write adds, may not be written to `log`, where it is a wave's Yard
/// Log and they hold the parent's stage that opened it; none where they add no stage, or the
/// parent's Yard Log is not found or cannot be read.
fn parent_stage_added(branch: &Branch, log: &YardLog, added: &[&Handle]) -> Option<String> {
    let link = log.root.parent?;
    // The parent is looked for only where the batch adds a stage.
    if added.is_empty() {
        return None;
    }
    let base = &log.root.base;
    let stage = branch
        .store
        .parent_root(&branch.git, base)
        .ok()
        .flatten()
        .and_then(Result::ok)
        .filter(|parent| parent.key == link.key)?
        .stages
        .into_iter()
        .find(|e| e.key == link.opened_by)?;
    added.contains(&&stage.id).then(|| belongs(&stage.id, base))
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

#[cfg(test)]
mod tests {
    use yardlog::log::Parent;
    use yardlog::{Handle, Key, StageKey, YardLogKey};

    use super::base_opened;
    use crate::yard::args::ParentArg;

    #[test]
    fn a_wave_opened_with_its_parent_takes_the_parent_s_branch_as_its_base_whatever_was_read_first()
    {
        let named = ParentArg {
            branch: "feat/product".to_owned(),
            stage: Handle::parse("w4").unwrap(),
        };
        let parent = Parent {
            key: YardLogKey::mint(),
            opened_by: StageKey::new(Key::mint()),
        };
        assert_eq!(
            base_opened(Some(parent), Some(&named), "develop"),
            "feat/product"
        );
        assert_eq!(base_opened(None, Some(&named), "develop"), "develop");
        assert_eq!(base_opened(None, None, "develop"), "develop");
    }
}

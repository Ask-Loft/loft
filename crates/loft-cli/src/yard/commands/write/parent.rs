//! A wave's parent in `loft yard write` (the Feature "Nest a branch under a stage"): a write given
//! `--parent <branch>:<stage id>` records the parent's Yard Log and its stage, as it opens a wave's
//! Yard Log or in an open one that names no parent and whose base branch is the parent's; and every
//! write to a wave's Yard Log is refused where it adds the stage of the parent that opened the
//! wave. Both are settled under the branch's lock, by Yard Log as the lock finds it, so that no
//! write opened meanwhile slips between a look and the write. The parent's root is read before that
//! lock is taken, since reading it takes the parent's: a write that held both could wait forever on
//! another that holds them the other way around.

use yardlog::input::{Input, Request};
use yardlog::log::{Parent, Root};
use yardlog::write::Refusal;
use yardlog::{Format, Handle, YardLog};
use yardlog_store::{Held, YardStoreError};

use crate::yard::args::ParentArg;
use crate::yard::branch::{Branch, Unapplied, log_of};
use crate::yard::failure::{self, Failure};

/// The kind of every refusal this module makes.
const KIND: &str = "parent";

/// The root of a parent's Yard Log, as [`yardlog_store::YardStore::parent_root`] gives it.
type Found = Result<Option<Result<Root, Format>>, YardStoreError>;

/// Applies `change` under the branch's lock, as [`Branch::update`] does, to Yard Log as the lock
/// finds it and the parent [`settle`] gives. The parent's root is read before the lock is taken,
/// for Yard Log as it was `held`; where the lock finds that another branch's is needed, as after
/// another write opened the wave meanwhile, the lock is let go and that one is read.
pub(super) fn update<T>(
    branch: &Branch,
    named: Option<&ParentArg>,
    inputs: &[Input],
    held: &Held,
    change: impl Fn(Option<YardLog>, Option<Parent>) -> Result<(YardLog, T), Unapplied<Refusal>>,
) -> Result<Result<T, Refusal>, Failure> {
    let mut read = needed(named, log_of(held), inputs);
    loop {
        let found = match &read {
            Some(parent) => branch.store.parent_root(&branch.git, parent),
            None => Ok(None),
        };
        let applied = branch.update(|current| {
            let needs = needed(named, current.as_ref(), inputs);
            if needs.is_some() && needs != read {
                return Err(Unapplied::Refused(Err(needs)));
            }
            let parent = settle(branch, named, inputs, current.as_ref(), &found)
                .map_err(Unapplied::Failed)?;
            change(current, parent).map_err(|unapplied| match unapplied {
                Unapplied::Store(error) => Unapplied::Store(error),
                Unapplied::Refused(refusal) => Unapplied::Refused(Ok(refusal)),
                Unapplied::Failed(failure) => Unapplied::Failed(failure),
            })
        })?;
        match applied {
            Ok(value) => return Ok(Ok(value)),
            Err(Ok(refusal)) => return Ok(Err(refusal)),
            Err(Err(needs)) => read = needs,
        }
    }
}

/// The branch whose Yard Log's root the write needs to settle its parent by `log`: the one
/// `--parent` names, else the parent's of a wave to which the batch adds a stage.
fn needed(named: Option<&ParentArg>, log: Option<&YardLog>, inputs: &[Input]) -> Option<String> {
    if let Some(named) = named {
        return Some(named.branch.clone());
    }
    let log = log.filter(|log| log.root.parent.is_some())?;
    (!added_stages(Some(log), inputs).is_empty()).then(|| log.root.base.clone())
}

/// The parent the write records, where `--parent` names one, by `current`, Yard Log as the branch's
/// lock finds it, and `found`, the root of the parent's as it was read. Refuses a `--parent` given
/// to an open Yard Log that names a parent already or records another base branch than the
/// parent's, which no write changes, or naming a branch whose Yard Log is not found, cannot be
/// read, is newer, closed (by its agent or by the merge) or holds no such stage, and a write that
/// adds the parent's stage that opened the wave.
fn settle(
    branch: &Branch,
    named: Option<&ParentArg>,
    inputs: &[Input],
    current: Option<&YardLog>,
    found: &Found,
) -> Result<Option<Parent>, Failure> {
    let refuse = |message: String| Failure::Refused {
        fields: branch.fields(current.map_or(0, |log| log.root.revision)),
        errors: vec![failure::error(KIND, &message)],
    };
    let added = added_stages(current, inputs);
    let Some(named) = named else {
        return match current.and_then(|log| parent_stage_added(log, &added, found)) {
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
    parent_of(branch, named, found).map(Some).map_err(refuse)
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

/// The parent `named` names, whose root is `found`, or why it names none.
fn parent_of(branch: &Branch, named: &ParentArg, found: &Found) -> Result<Parent, String> {
    let parent = match found {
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
    match branch.merged_into(&named.branch, &parent.base, parent.key) {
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
/// parent's Yard Log, whose root is `found`, is not found or cannot be read.
fn parent_stage_added(log: &YardLog, added: &[&Handle], found: &Found) -> Option<String> {
    let link = log.root.parent?;
    let Ok(Some(Ok(parent))) = found else {
        return None;
    };
    if parent.key != link.key {
        return None;
    }
    let stage = parent.stages.iter().find(|e| e.key == link.opened_by)?;
    added
        .contains(&&stage.id)
        .then(|| belongs(&stage.id, &log.root.base))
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
    use std::fs;

    use serde_json::json;
    use software_plant::GitScenario;
    use yardlog::input::read_batch;
    use yardlog::log::Parent;
    use yardlog::write::{Context, Reports, write};
    use yardlog::{Agent, Handle, Key, StageKey, Time, YardLog, YardLogKey};
    use yardlog_store::git::YardGit;
    use yardlog_store::{Held, Place, YardStoreError};

    use super::{Failure, base_opened, update};
    use crate::yard::args::{Beyond, ParentArg};
    use crate::yard::branch::Branch;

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

    #[test]
    fn a_stage_of_the_parent_s_is_refused_where_another_write_opened_the_wave_after_the_first_look()
    {
        let dir = std::env::temp_dir().join(format!("loft-parent-{}", Key::mint()));
        fs::create_dir_all(&dir).unwrap();
        let git = || {
            let installed = GitScenario::clean_on("feat/w4").install(&dir);
            YardGit::from_command(move || installed.git())
        };
        let place = |branch: &str| Place {
            tree: dir.clone(),
            branch: Some(branch.to_owned()),
            checked_out: Some("feat/w4".to_owned()),
            common_dir: dir.join(".git"),
            git_yard: dir.join(".git").join("yard"),
        };
        let at = |branch| Branch::at(git(), place(branch), Beyond { port: 7411 });
        let (Ok(product), Ok(wave)) = (at("feat/product"), at("feat/w4")) else {
            panic!("the Yard Logs are found");
        };
        let context = Context {
            at: Time::from_unix_seconds(1_792_670_400).unwrap(),
            agent: Agent::main("session-a"),
            base: None,
            send: false,
        };
        let open = |branch, base| YardLog::open(branch, base, context.at, context.agent.clone());
        let inputs = read_batch(&json!([{"id": "w4", "kind": "stage", "title": "Wave"}])).unwrap();
        let mut parent = open("feat/product", "develop");
        write(&mut parent, &inputs, &context, &Reports::new()).unwrap();
        let link = Parent {
            key: parent.root.key,
            opened_by: parent.root.stages[0].key,
        };
        let mut log = open("feat/w4", "feat/product");
        log.root.parent = Some(link);
        for (branch, log) in [(&product, parent), (&wave, log)] {
            let written = branch.store.update(|_| Ok::<_, YardStoreError>((log, ())));
            written.unwrap();
        }
        // The write looked before the wave was opened, and so read no parent.
        let applied = update(&wave, None, &inputs, &Held::Absent, |current, _| {
            Ok((current.unwrap(), ()))
        });
        fs::remove_dir_all(&dir).ok();
        let message = applied
            .map_err(Failure::message)
            .expect_err("it is refused");
        assert!(
            message.contains("`w4` belongs to the Yard Log of"),
            "{message}"
        );
    }
}

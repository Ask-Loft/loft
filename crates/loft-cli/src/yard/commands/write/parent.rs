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

/// What [`screen`] saw before the branch's lock is taken: whether `--parent` was given, whether
/// Yard Log was open, and the parent it found.
pub(super) struct Screened {
    named: bool,
    held_open: bool,
    found: Option<Parent>,
}

/// The parent the write records as it opens Yard Log, where `--parent` names one; refuses the
/// write where `--parent` names a branch whose Yard Log is not found, cannot be read, is newer,
/// closed or holds no such stage, or where the batch adds the parent's stage that opened the
/// wave. What the lock finds is settled by [`Screened::under_lock`].
pub(super) fn screen(
    branch: &Branch,
    held: &Held,
    named: Option<&ParentArg>,
    inputs: &[Input],
) -> Result<Screened, Failure> {
    let refuse = |message: String| branch.refused(held, vec![failure::error(KIND, &message)]);
    let log = log_of(held);
    let screened = |found| Screened {
        named: named.is_some(),
        held_open: log.is_some(),
        found,
    };
    let added = added_stages(log, inputs);
    if let Some(named) = named {
        if log.is_some() {
            return Ok(screened(None));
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
        return Ok(screened(Some(Parent {
            key: parent.key,
            opened_by: stage.key,
        })));
    }
    match log.and_then(|log| parent_stage_added(branch, log, inputs)) {
        Some(message) => Err(refuse(message)),
        None => Ok(screened(None)),
    }
}

/// Why `inputs` may not be written to `log`, where it is a wave's Yard Log and they add the
/// parent's stage that opened it; none where they add no stage, or the parent's Yard Log is not
/// found or cannot be read.
fn parent_stage_added(branch: &Branch, log: &YardLog, inputs: &[Input]) -> Option<String> {
    let link = log.root.parent?;
    let added = added_stages(Some(log), inputs);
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

/// Where a write given `--parent` stands once the branch's lock is taken.
#[derive(Debug, PartialEq, Eq)]
enum Opening {
    /// It opens Yard Log with the parent [`screen`] found.
    Opens,
    /// Yard Log is open, at this revision: as the write began, or another write opened it since.
    Open(u64),
    /// Yard Log was open as the write began, so no parent was looked for, and is gone since.
    Gone,
}

/// The Yard Log the lock finds whose parent's stage [`screen`] could not check: one another write
/// opened with a parent after this write found none.
fn unchecked(held_open: bool, current: Option<&YardLog>) -> Option<&YardLog> {
    current.filter(|log| !held_open && log.root.parent.is_some())
}

fn opening(current: Option<&YardLog>, parent: Option<&Parent>) -> Opening {
    match (current, parent) {
        (Some(open), _) => Opening::Open(open.root.revision),
        (None, None) => Opening::Gone,
        (None, Some(_)) => Opening::Opens,
    }
}

impl Screened {
    /// The parent the write records as it opens Yard Log.
    pub(super) const fn parent(&self) -> Option<Parent> {
        self.found
    }

    /// Refuses, under the branch's lock, a write given `--parent` where Yard Log is open as it
    /// is applied, or was open as it began and is gone since, and a write that adds the parent's
    /// stage to a wave's Yard Log another write opened after [`screen`] looked.
    pub(super) fn under_lock(
        &self,
        branch: &Branch,
        inputs: &[Input],
        current: Option<&YardLog>,
    ) -> Result<(), Failure> {
        let name = branch.store.branch();
        let (revision, message) = match (self.named, opening(current, self.found.as_ref())) {
            (false, _) => match unchecked(self.held_open, current) {
                Some(log) => match parent_stage_added(branch, log, inputs) {
                    Some(message) => (log.root.revision, message),
                    None => return Ok(()),
                },
                None => return Ok(()),
            },
            (true, Opening::Opens) => return Ok(()),
            (true, Opening::Open(revision)) => (
                revision,
                format!(
                    "Yard Log of `{name}` is already open: `--parent` names a wave's parent only as the write opens its Yard Log"
                ),
            ),
            (true, Opening::Gone) => (
                0,
                format!(
                    "Yard Log of `{name}` was open as this write began and is gone since: write again"
                ),
            ),
        };
        Err(Failure::Refused {
            fields: branch.fields(revision),
            errors: vec![failure::error(KIND, &message)],
        })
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

#[cfg(test)]
mod tests {
    use yardlog::log::Parent;
    use yardlog::{Agent, Key, StageKey, Time, YardLog, YardLogKey};

    use super::{Opening, opening, unchecked};

    fn parent() -> Parent {
        Parent {
            key: YardLogKey::mint(),
            opened_by: StageKey::new(Key::mint()),
        }
    }

    #[test]
    fn a_parent_write_is_settled_by_the_yard_log_the_lock_finds() {
        let at = Time::from_unix_seconds(0).unwrap();
        let open = YardLog::open("feat/w4", "feat/product", at, Agent::main("s1"));
        let found = parent();
        assert_eq!(opening(None, Some(&found)), Opening::Opens);
        assert_eq!(opening(Some(&open), Some(&found)), Opening::Open(0));
        assert_eq!(opening(Some(&open), None), Opening::Open(0));
        assert_eq!(opening(None, None), Opening::Gone);
    }

    #[test]
    fn the_lock_checks_again_a_wave_s_yard_log_another_write_opened_after_the_screen_looked() {
        let at = Time::from_unix_seconds(0).unwrap();
        let plain = YardLog::open("feat/w4", "feat/product", at, Agent::main("s1"));
        let mut wave = plain.clone();
        wave.root.parent = Some(parent());
        assert_eq!(unchecked(false, Some(&wave)), Some(&wave));
        assert_eq!(unchecked(true, Some(&wave)), None);
        assert_eq!(unchecked(false, Some(&plain)), None);
        assert_eq!(unchecked(false, None), None);
    }
}

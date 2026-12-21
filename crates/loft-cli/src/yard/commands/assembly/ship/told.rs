//! A sub-assembly's merge or drop told to its main Assembly (the Feature "Ship a split feature").
//! Once the sub-assembly's own write records it, the main's Yard Log, the one the worktree on the
//! main's branch holds, found by the key the sub-assembly's root names, records it in a write of
//! its own, under the main's lock: the main's task for the sub-assembly made done with the merge
//! commit and the move of its base, or dropped with the drop's reason. Where no worktree holds the
//! main's Yard Log, or it does not take the record, the sub-assembly's record stands alone, and
//! the result says that the main was not told, and why.

use serde_json::{Value, json};
use yardlog::record::keys::BlockKey;
use yardlog::write::split::{self, Told, Untold};
use yardlog::{Agent, Time, YardLog, YardLogKey};
use yardlog_store::Held;
use yardlog_store::git::YardGit;

use crate::yard::branch::{Branch, Unapplied};
use crate::yard::working_tree::wrote;

/// The main Assembly a sub-assembly's Yard Log names: the sub-assembly's own Yard Log, the main's
/// and the main's task for it.
#[derive(Debug, Clone, Copy)]
pub struct MainOf {
    sub: YardLogKey,
    main: YardLogKey,
    task: BlockKey,
}

impl MainOf {
    /// The main Assembly the Yard Log `log` names, where it is a sub-assembly's.
    pub fn of(log: &YardLog) -> Option<Self> {
        let parent = log.root.parent.filter(|_| log.is_sub_assembly())?;
        Some(Self {
            sub: log.root.key,
            main: parent.key,
            task: parent.task?,
        })
    }
}

/// What a sub-assembly records in its main: its merge, by its merge commit, or its drop, for the
/// person's reason.
pub enum Record<'a> {
    Merged(&'a str),
    Dropped(&'a str),
}

/// Tells the main Assembly `of` names, from the sub-assembly's branch `branch`, of its merge or
/// drop `record`, as `agent` at `at`: what the result gives under `main`, whether the main was
/// told, with its key, and its branch, the task and its revision where it was, or why it was not.
pub fn tell(
    branch: &Branch,
    of: MainOf,
    record: &Record<'_>,
    (agent, at): (&Agent, Time),
) -> Value {
    let key = of.main.to_string();
    match told(branch, of, record, (agent, at)) {
        Ok((main, told)) => json!({
            "told": true,
            "key": key,
            "branch": main.store.branch(),
            "task": told.task.as_str(),
            "revision": told.revision,
        }),
        Err(why) => json!({ "told": false, "key": key, "why": why }),
    }
}

/// Records `record` in the main Assembly `of` names, as `agent` at `at`: the main's branch and
/// what the record told; or why the main took no record.
fn told(
    branch: &Branch,
    of: MainOf,
    record: &Record<'_>,
    (agent, at): (&Agent, Time),
) -> Result<(Branch, Told), String> {
    let main = main_branch(branch, of.main)?;
    let task = of.task.to_string();
    let applied = main.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(None))?;
        let told = match record {
            Record::Merged(commit) => {
                split::record_merged(&mut log, &task, (commit, Some(of.sub)), (agent, at))
            }
            Record::Dropped(reason) => {
                split::record_dropped(&mut log, &task, (reason, of.sub), (agent, at))
            }
        };
        let told = told.map_err(|why: Untold| Unapplied::Refused(Some(why)))?;
        Ok((log, told))
    });
    match applied {
        Ok(Ok(told)) => {
            if told.wrote {
                wrote(agent, main.tree(), at);
            }
            Ok((main, told))
        }
        Ok(Err(Some(why))) => Err(why.to_string()),
        Ok(Err(None)) => Err("the main's worktree holds its Yard Log no longer".to_owned()),
        Err(failure) => Err(failure.said()),
    }
}

/// The main Assembly's Yard Log whose key is `key`, as the worktree on its branch holds it, beside
/// the sub-assembly's branch `branch`; or why there is none.
fn main_branch(branch: &Branch, key: YardLogKey) -> Result<Branch, String> {
    let place = match branch.store.main_by_key(&branch.git, key) {
        Ok(Some((place, Held::Log(_)))) => place,
        Ok(Some((_, Held::Newer(format)))) => {
            return Err(format!(
                "the main Assembly's Yard Log, {key}, is `{format}`, newer than this `loft` reads"
            ));
        }
        Ok(Some((_, Held::Absent)) | None) => {
            return Err(format!(
                "no worktree on the main Assembly's branch holds its Yard Log, {key}: tell its \
                 agent, which records the merge with `loft yard assembly pr --task`, or drops its \
                 task"
            ));
        }
        Err(error) => {
            return Err(format!(
                "the main Assembly's Yard Log, {key}, cannot be read: {error}"
            ));
        }
    };
    Branch::at(YardGit::default(), place, branch.beyond.clone()).map_err(|failure| failure.said())
}

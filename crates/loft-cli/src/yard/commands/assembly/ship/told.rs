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
        let main = log.main_ref()?;
        Some(Self {
            sub: log.root.key,
            main: main.key,
            task: main.task,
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
    let key = of.main;
    let (main, _) = branch.main_by_key(key).map_err(|unfound| {
        unfound.said(|| {
            format!(
                "no worktree on the main Assembly's branch holds its Yard Log, {key}: tell its \
                 agent, which records the merge with `loft yard assembly pr --task`, or drops its \
                 task"
            )
        })
    })?;
    let task = of.task.to_string();
    let applied = main.write_beside("the main's worktree holds its Yard Log no longer", |log| {
        let told = match record {
            Record::Merged(commit) => {
                split::record_merged(log, &task, (commit, Some(of.sub)), (agent, at))
            }
            Record::Dropped(reason) => {
                split::record_dropped(log, &task, (reason, of.sub), (agent, at))
            }
        };
        told.map_err(Unapplied::Refused)
    })?;
    let told = applied.map_err(|why: Untold| why.to_string())?;
    if told.wrote {
        wrote(agent, main.tree(), at);
    }
    Ok((main, told))
}

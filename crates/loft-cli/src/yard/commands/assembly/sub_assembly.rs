//! `loft yard assembly start --parent <branch>:<task id>` (the Feature "Start a sub-assembly"):
//! opens the branch's Yard Log as a sub-assembly of the main Assembly on `<branch>`, for the
//! sub-assembly of its split that the main's task names. The main's Yard Log is the one the
//! worktree on its branch holds, read whole, and every check of it is made before anything is
//! written: no worktree there holding a readable Yard Log, a main that is a sub-assembly or is not
//! at Build with its plan approved, and a task that is not open, names no sub-assembly of the
//! split or names one that has started, are each refused. The sub-assembly opens on the main's
//! base branch, whatever git's reflog or `--default-base` says, under the split's name.
//!
//! The main's task claims the sub-assembly before its Yard Log is saved, so that a refused start
//! writes no file in either worktree, however many starts of one task run at once. Under the
//! sub-assembly's lock, its Yard Log is made with its key; then, in a write of the main's own
//! under the main's lock, the task records that key and the branch, checked again as the main
//! then is, and stays open; only then is the sub-assembly's Yard Log saved. A start whose claim
//! is refused saves nothing. Where the sub-assembly's Yard Log then cannot be saved, the main's
//! task takes its claim back. A start cut short between the two saves leaves the task naming a Yard
//! Log that the worktree on its branch never held: a new start of the task takes that claim back,
//! in a write of the main's own, and starts again. The sub-assembly's lock is the one taken first:
//! no write takes a sub-assembly's lock while it holds its main's.

use serde_json::{Value, json};
use yardlog::record::keys::BlockKey;
use yardlog::write::start::Start;
use yardlog::write::sub_assembly::{self, FromMain, Unsplit};
use yardlog::{Agent, Time, YardLog, YardLogKey};
use yardlog_store::Held;

use super::opening::{self, own_base};
use crate::yard::args::MainArg;
use crate::yard::branch::{Branch, Unapplied};
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::wrote;

/// The kind of every refusal of the main and of its task.
const KIND: &str = "parent";

/// Starts the sub-assembly on `branch`, which has no Yard Log, for the task `named` of its main, as
/// `agent` at `at`, the branch's head at `head`; gives the result's fields.
pub(super) fn start(
    branch: &Branch,
    named: &MainArg,
    (agent, at): (&Agent, Time),
    head: Option<String>,
) -> Result<Value, Failure> {
    let refuse = |message: String| branch.refused(&Held::Absent, vec![refusal(&message)]);
    let (main_branch, main) = main_of(branch, named).map_err(refuse)?;
    let main = taken_back(branch, (&main_branch, main), named, (agent, at)).map_err(refuse)?;
    let from =
        sub_assembly::from_main(&main, &named.task).map_err(|why| refuse(why.to_string()))?;
    let name = branch.store.branch().to_owned();
    if from.base == name {
        return Err(branch.refused(&Held::Absent, vec![own_base(&name)]));
    }
    let opening = Start {
        branch: name.clone(),
        base: from.base.clone(),
        name: from.name.clone(),
        at,
        agent: agent.clone(),
        head,
    };
    let mut claimed = None;
    let opened = opening::first_write(branch, || {
        let made = sub_assembly::start(&opening, &from);
        let (log, written) = made.map_err(|why| opening::invalid(&why))?;
        claim(&main_branch, &from, (log.root.key, &name), (agent, at))?;
        claimed = Some(log.root.key);
        Ok((log, written))
    });
    let (mut fields, _) = match (opened, claimed) {
        (Ok(opened), _) => opened,
        (Err(unsaved), Some(key)) => {
            return Err(released(
                &main_branch,
                (from.main.task, key),
                unsaved,
                (agent, at),
            ));
        }
        (Err(failure), None) => return Err(failure),
    };
    wrote(agent, main_branch.tree(), at);
    fields["base"] = json!(from.base);
    fields["parent"] = json!({
        "key": main.root.key.to_string(),
        "branch": named.branch,
        "task": from.main.task.to_string(),
    });
    Ok(fields)
}

/// The main's Yard Log, whole, as the worktree on its branch holds it, with that worktree's
/// branch; or why there is none to start from.
fn main_of(branch: &Branch, named: &MainArg) -> Result<(Branch, YardLog), String> {
    let main = &named.branch;
    let (at, log) = branch.log_on(main, None).map_err(|unfound| {
        unfound.said(|| {
            format!(
                "no worktree on `{main}` holds its Yard Log under `.yard/{main}/`: a sub-assembly \
                 starts from its main Assembly's Yard Log, in the worktree on the main's branch"
            )
        })
    })?;
    let shipped = branch.merged_into(main, &log.root.base);
    if shipped.map_err(|error| format!("Yard Log of `{main}` cannot be read: {error}"))? {
        return Err(format!(
            "Yard Log of `{main}` is closed by the merge: its base branch `{}` holds it",
            log.root.base
        ));
    }
    Ok((at, log))
}

/// The main's Yard Log `main`, on `main_branch`, once its task `named` took back, as `agent` at
/// `at`, a start cut short: one the task records as started whose Yard Log the worktree on the
/// branch it records does not hold, read under that Yard Log's lock, so that a start still saving
/// it is waited for, and where no worktree on that branch is on disk. `main` as it is where the
/// task would refuse a start for any other reason, or the Yard Log it records was saved, or cannot
/// be read: the start is then refused as ever. Where the main's task took the claim back, the main
/// as that write left it.
fn taken_back(
    branch: &Branch,
    (main_branch, main): (&Branch, YardLog),
    named: &MainArg,
    (agent, at): (&Agent, Time),
) -> Result<YardLog, String> {
    if !matches!(
        sub_assembly::from_main(&main, &named.task),
        Err(Unsplit::Started { .. })
    ) {
        return Ok(main);
    }
    let Some((task, started)) = sub_assembly::recorded_start(&main, &named.task) else {
        return Ok(main);
    };
    let held = branch.store.held_on(&branch.git, &started.branch);
    if !matches!(held, Ok(Held::Absent)) {
        return Ok(main);
    }
    let key = started.key;
    let applied = main_branch.write_beside("it holds no Yard Log", |log| {
        sub_assembly::release_started(log, task, key, (agent, at)).ok_or(Unapplied::Refused(()))?;
        Ok(log.clone())
    });
    match applied? {
        Ok(released) => {
            wrote(agent, main_branch.tree(), at);
            Ok(released)
        }
        // Another write changed the task since it was read: the start reads it again.
        Err(()) => main_of(branch, named).map(|(_, main)| main),
    }
}

/// Records in the main's Yard Log, under its lock, that the sub-assembly its task names started
/// as the Yard Log `key` on `branch`, before that Yard Log is saved: the refusal, where the task
/// as the main now is takes no start, or the failure, where the main's Yard Log was not written.
fn claim(
    main: &Branch,
    from: &FromMain,
    (key, branch): (YardLogKey, &str),
    (agent, at): (&Agent, Time),
) -> Result<(), Unapplied<Value>> {
    let task = from.main.task;
    let applied = main.write_beside("it holds no Yard Log", |log| {
        sub_assembly::record_started(log, task, (key, branch), (agent, at))
            .map_err(Unapplied::Refused)
    });
    let applied = applied.map_err(|why| {
        let message = format!(
            "Yard Log of `{}` did not record the sub-assembly in its task `{}`, so it did not \
             start: {why}",
            main.store.branch(),
            from.task
        );
        Unapplied::Failed(Failure::one(KIND, message))
    })?;
    applied.map_err(|why: Unsplit| Unapplied::Refused(refusal(&why.to_string())))?;
    Ok(())
}

/// The failure of a start whose Yard Log was not saved, `unsaved`, once the main's task `task`
/// took back its claim on the Yard Log `key`, as `agent` at `at`; where it could not, the failure
/// says so too.
fn released(
    main: &Branch,
    (task, key): (BlockKey, YardLogKey),
    unsaved: Failure,
    (agent, at): (&Agent, Time),
) -> Failure {
    let applied = main.write_beside("it holds no Yard Log", |log| {
        sub_assembly::release_started(log, task, key, (agent, at)).ok_or(Unapplied::Refused(()))
    });
    match applied {
        Ok(Ok(_)) => {
            wrote(agent, main.tree(), at);
            unsaved
        }
        Ok(Err(())) => unsaved,
        Err(why) => Failure::one(
            KIND,
            format!(
                "the sub-assembly's Yard Log {key} was not saved: {}; and Yard Log of `{}` still \
                 records it as started in its task: {why}",
                unsaved.said(),
                main.store.branch()
            ),
        ),
    }
}

fn refusal(message: &str) -> Value {
    failure::error(KIND, message)
}

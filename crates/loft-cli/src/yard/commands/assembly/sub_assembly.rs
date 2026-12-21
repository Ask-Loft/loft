//! `loft yard assembly start --parent <branch>:<task id>` (the Feature "Start a sub-assembly"):
//! opens the branch's Yard Log as a sub-assembly of the main Assembly on `<branch>`, for the
//! sub-assembly of its split that the main's task names. The main's Yard Log is the one the
//! worktree on its branch holds, read whole, and every check of it is made before anything is
//! written: no worktree there holding a readable Yard Log, a main that is a sub-assembly or is not
//! at Build with its plan approved, and a task that is not open, names no sub-assembly of the
//! split or names one that has started, are each refused. The sub-assembly opens on the main's
//! base branch, whatever git's reflog or `--default-base` says, under the split's name; then, in a
//! write of its own under the main's lock, the main's task records the sub-assembly's key and
//! branch, and stays open.

use serde_json::{Value, json};
use yardlog::write::start::Start;
use yardlog::write::sub_assembly::{self, FromMain, Unsplit};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::Held;
use yardlog_store::git::YardGit;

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
    let (mut fields, key) = opening::first_write(branch, || sub_assembly::start(&opening, &from))?;
    record(&main_branch, &from, (key, &name), (agent, at)).map_err(|why| {
        let message = format!(
            "the sub-assembly started on `{name}` as {key}, and Yard Log of `{}` did not record it \
             in its task `{}`: {why}",
            named.branch, from.task
        );
        Failure::one(KIND, message)
    })?;
    fields["base"] = json!(from.base);
    fields["parent"] = json!({
        "key": main.root.key.to_string(),
        "branch": named.branch,
        "task": from.parent.task.map(|task| task.to_string()),
    });
    Ok(fields)
}

/// The main's Yard Log, whole, as the worktree on its branch holds it, with that worktree's
/// branch; or why there is none to start from.
fn main_of(branch: &Branch, named: &MainArg) -> Result<(Branch, YardLog), String> {
    let main = &named.branch;
    let found = match branch.store.main_log(&branch.git, main) {
        Ok(Some((place, Held::Log(log)))) => (place, *log),
        Ok(Some((_, Held::Newer(format)))) => {
            return Err(format!(
                "Yard Log of `{main}` is `{format}`, newer than this `loft` reads"
            ));
        }
        Ok(Some((_, Held::Absent)) | None) => {
            return Err(format!(
                "no worktree on `{main}` holds its Yard Log under `.yard/{main}/`: a sub-assembly \
                 starts from its main Assembly's Yard Log, in the worktree on the main's branch"
            ));
        }
        Err(error) => return Err(format!("Yard Log of `{main}` cannot be read: {error}")),
    };
    let (place, log) = found;
    let shipped = branch.merged_into(main, &log.root.base);
    if shipped.map_err(|error| format!("Yard Log of `{main}` cannot be read: {error}"))? {
        return Err(format!(
            "Yard Log of `{main}` is closed by the merge: its base branch `{}` holds it",
            log.root.base
        ));
    }
    let at = Branch::at(YardGit::default(), place, branch.beyond.clone())
        .map_err(|failure| format!("Yard Log of `{main}` cannot be read: {}", said(&failure)))?;
    Ok((at, log))
}

/// Records in the main's Yard Log, under its lock, that the sub-assembly its task names started
/// as the Yard Log `key` on `branch`; or why it did not.
fn record(
    main: &Branch,
    from: &FromMain,
    (key, branch): (yardlog::YardLogKey, &str),
    (agent, at): (&Agent, Time),
) -> Result<(), String> {
    let task = from
        .parent
        .task
        .expect("a sub-assembly names its main's task");
    let applied = main.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(None))?;
        let revision = sub_assembly::record_started(&mut log, task, (key, branch), (agent, at))
            .map_err(|why: Unsplit| Unapplied::Refused(Some(why)))?;
        Ok((log, revision))
    });
    match applied {
        Ok(Ok(_)) => {
            wrote(agent, main.tree(), at);
            Ok(())
        }
        Ok(Err(Some(why))) => Err(why.to_string()),
        Ok(Err(None)) => Err("it holds no Yard Log".to_owned()),
        Err(failure) => Err(said(&failure)),
    }
}

fn refusal(message: &str) -> Value {
    failure::error(KIND, message)
}

/// What `failure` says: its messages, joined.
fn said(failure: &Failure) -> String {
    let errors = match failure {
        Failure::Usage(message) => return message.clone(),
        Failure::Stopped(stop) => &stop.errors,
        Failure::Refused { errors, .. } | Failure::Partial { errors, .. } => errors,
    };
    let messages: Vec<&str> = (errors.iter())
        .filter_map(|error| error["message"].as_str())
        .collect();
    messages.join("; ")
}

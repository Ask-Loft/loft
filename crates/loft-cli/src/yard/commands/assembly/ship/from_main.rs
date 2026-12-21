//! The merge of a sub-assembly's pull request recorded by its main Assembly's agent, `loft yard
//! assembly pr --task <id>` (the Feature "Ship a split feature"), as the main checks its
//! sub-assemblies' pull requests with the forge's own command line where a sub-assembly's session
//! has ended. In one Act of the main's Yard Log, the task, which names a started sub-assembly, is
//! made done with the merge commit as the commit that completed it, and the move of the main's
//! base is recorded, as the sub-assembly's own record of its merge does. Then, in a write of its
//! own, the sub-assembly's Yard Log takes the record of its pull request as merged, which ships it
//! and closes it, where a worktree on its branch holds it. A merge recorded already is left as it
//! is, on either side.

use serde_json::{Value, json};
use yardlog::Actor;
use yardlog::record::assembly::Assembly;
use yardlog::record::body::SubAssemblyLog;
use yardlog::write::ship::{Pull, pull};
use yardlog::write::split::{self, Untold};
use yardlog_store::Held;
use yardlog_store::git::YardGit;

use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::commands::assembly::shipped;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::wrote;

/// Records, on the main Assembly's branch `branch`, Yard Log as it is `held`, the merge of the
/// pull request `record` by its merge commit `commit`, for the main's task `named`: the outcome,
/// `recorded` where either Yard Log took a record and `unchanged` where both held it, and the
/// result's fields.
pub fn record(
    branch: &Branch,
    held: &Held,
    named: &str,
    (record, commit): (&Pull, &str),
) -> Result<(&'static str, Value), Failure> {
    branch.refuse_if_merged(held)?;
    let (agent, at) = (&record.agent, record.at);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let told = split::record_merged(&mut log, named, (commit, None), (agent, at))
            .map_err(|why| Unapplied::Refused(refusal(&why)))?;
        let assembly = super::left(&log);
        Ok((log, (told, assembly)))
    })?;
    let (told, assembly) = match applied {
        Ok(applied) => applied,
        Err(error) => return Err(branch.refused(&branch.store.read()?, vec![error])),
    };
    if told.wrote {
        wrote(agent, branch.tree(), at);
    }
    let (sub, sub_wrote) = in_sub(branch, &told.sub, record);
    let mut fields = branch.fields(told.revision);
    fields["assembly"] = assembly;
    fields["task"] = json!({ "id": told.task.as_str(), "commit": commit });
    fields["subAssembly"] = sub;
    let outcome = if told.wrote || sub_wrote {
        "recorded"
    } else {
        "unchanged"
    };
    Ok((outcome, fields))
}

/// Where the merge is recorded on the side of the sub-assembly that runs at `started`, beside the
/// main's branch `branch`: its key and branch, and whether its Yard Log holds the record, at its
/// revision, or why not; and whether this record wrote it.
fn in_sub(branch: &Branch, started: &SubAssemblyLog, record: &Pull) -> (Value, bool) {
    let mut given = json!({ "key": started.key.to_string(), "branch": started.branch });
    match recorded_in(branch, started, record) {
        Ok((revision, wrote)) => {
            given["recorded"] = json!(true);
            given["revision"] = json!(revision);
            (given, wrote)
        }
        Err(why) => {
            given["recorded"] = json!(false);
            given["why"] = json!(why);
            (given, false)
        }
    }
}

/// Records `record` in the Yard Log of the sub-assembly that runs at `started`, as the worktree on
/// its branch holds it: its revision, and whether this wrote it, which it does not where its merge
/// is recorded already; or why it takes no record.
fn recorded_in(
    branch: &Branch,
    started: &SubAssemblyLog,
    record: &Pull,
) -> Result<(u64, bool), String> {
    let on = &started.branch;
    let place = match branch.store.log_on(&branch.git, on) {
        Ok(Some((place, Held::Log(log)))) if log.root.key == started.key => place,
        Ok(Some((_, Held::Log(log)))) => {
            return Err(format!(
                "the worktree on `{on}` holds the Yard Log {}, and not the sub-assembly's, {}",
                log.root.key, started.key
            ));
        }
        Ok(Some((_, Held::Newer(format)))) => {
            return Err(format!(
                "Yard Log of `{on}` is `{format}`, newer than this `loft` reads"
            ));
        }
        Ok(Some((_, Held::Absent)) | None) => {
            return Err(format!(
                "no worktree on `{on}` holds the sub-assembly's Yard Log, so the merge is recorded \
                 in the main alone"
            ));
        }
        Err(error) => return Err(format!("Yard Log of `{on}` cannot be read: {error}")),
    };
    let sub = Branch::at(YardGit::default(), place, branch.beyond.clone())
        .map_err(|failure| failure.said())?;
    let settler = record.agent.clone();
    sub.open(record.at, || Ok(Actor::Agent(settler)))
        .map_err(|failure| failure.said())?;
    let applied = sub.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(None))?;
        if log.assembly().is_some_and(Assembly::merge_recorded) {
            let revision = log.root.revision;
            return Ok((log, (revision, false)));
        }
        let facts = sub.facts(Some(&log), None).map_err(Unapplied::Failed)?;
        let (_, revision) =
            pull(&mut log, record, &facts).map_err(|why| Unapplied::Refused(Some(why)))?;
        Ok((log, (revision, true)))
    });
    match applied {
        Ok(Ok((revision, wrote_it))) => {
            if wrote_it {
                wrote(&record.agent, sub.tree(), record.at);
                shipped::keep(&sub.store);
            }
            Ok((revision, wrote_it))
        }
        Ok(Err(Some(why))) => Err(why.to_string()),
        Ok(Err(None)) => Err(format!(
            "the worktree on `{on}` holds its Yard Log no longer"
        )),
        Err(failure) => Err(failure.said()),
    }
}

/// The error of a main's task that takes no record of a sub-assembly's merge, naming the task.
fn refusal(why: &Untold) -> Value {
    let kind = match why {
        Untold::Plain { .. } => "plain",
        Untold::Closed { .. } => "closed",
        Untold::NoTask { .. }
        | Untold::Unnamed { .. }
        | Untold::Unstarted { .. }
        | Untold::Other { .. }
        | Untold::Dropped { .. }
        | Untold::Done { .. } => "task",
    };
    failure::error(kind, &why.to_string())
}

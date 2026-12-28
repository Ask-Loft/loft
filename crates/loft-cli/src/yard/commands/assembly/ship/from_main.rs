//! The merge of a sub-assembly's pull request recorded by its main Assembly's agent, `loft yard
//! assembly pr --task <id>` (the Feature "Ship a split feature"), as the main checks its
//! sub-assemblies' pull requests with the forge's own command line where a sub-assembly's session
//! has ended. In one Act of the main's Yard Log, the task, which names a started sub-assembly, is
//! made done with the merge commit as the commit that completed it, and the move of the main's
//! base is recorded, as the sub-assembly's own record of its merge does. Then, in a write of its
//! own, the sub-assembly's Yard Log takes the record of its pull request as merged, which ships it
//! and closes it, where a worktree on its branch holds it. A merge recorded already is left as it
//! is, on either side. The merge is told to the main's last session where another session's
//! agent recorded it (the Feature "Tell each side of a split what the other did").

use serde_json::{Value, json};
use yardlog::Actor;
use yardlog::record::assembly::Assembly;
use yardlog::record::body::SubAssemblyLog;
use yardlog::write::ship::{Pull, pull};
use yardlog::write::split::{self, Untold};
use yardlog_store::Held;

use super::told::merged;
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::notices;
use crate::yard::commands::assembly::shipped;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{last, wrote};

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
        let notice = (told.wrote)
            .then(|| merged(&log, told.sub.key, (told.task.as_str(), commit)))
            .flatten();
        Ok((log, (told, assembly, notice)))
    })?;
    let (told, assembly, notice) = match applied {
        Ok(applied) => applied,
        Err(error) => return Err(branch.refused(&branch.store.read()?, vec![error])),
    };
    if told.wrote {
        wrote(agent, branch.tree(), at);
    }
    if let Some((name, text)) = notice {
        let (key, on) = (told.sub.key, told.sub.branch.as_str());
        let about = notices::Told {
            name: &name,
            key,
            branch: on,
        };
        last::tell(branch.tree(), (&about, &text), Some(agent), at);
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
    let (sub, _) = branch.log_on(on, Some(started.key)).map_err(|unfound| {
        unfound.said(|| {
            format!(
                "no worktree on `{on}` holds the sub-assembly's Yard Log, so the merge is recorded \
                 in the main alone"
            )
        })
    })?;
    let settler = record.agent.clone();
    sub.open(record.at, || Ok(Actor::Agent(settler)))
        .map_err(|failure| failure.said())?;
    let gone = format!("the worktree on `{on}` holds its Yard Log no longer");
    let applied = sub.write_beside(&gone, |log| {
        if log.assembly().is_some_and(Assembly::merge_recorded) {
            return Ok((log.root.revision, false));
        }
        let facts = sub.facts(Some(log), None).map_err(Unapplied::Failed)?;
        let (_, revision) = pull(log, record, &facts).map_err(Unapplied::Refused)?;
        Ok((revision, true))
    })?;
    let (revision, wrote_it) = applied.map_err(|why| why.to_string())?;
    if wrote_it {
        wrote(&record.agent, sub.tree(), record.at);
        shipped::keep(&sub.store);
    }
    Ok((revision, wrote_it))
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

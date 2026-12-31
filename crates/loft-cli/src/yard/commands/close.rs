//! `loft yard close` (the Close Yard Log Feature): marks the branch's Yard Log closed with the
//! Act of the close, withdrawing every open submission; closed Yard Log takes no more writes or
//! answers, but for the record of the publish that follows its merge and, in an Assembly's Yard Log,
//! the record of how the Assembly ended, as `loft yard assembly pr` takes it, and its drop. With
//! `--drop` and the person's reason it drops the branch's Assembly (the Feature "Drop an Assembly"),
//! whose Yard Log an agent may have closed already: the command records the drop with the reason and
//! the branch's head commit, and the cycle the Assembly was in ends as dropped. A drop of a plain
//! Yard Log, with no reason or of an Assembly that is shipped or dropped already is refused and
//! records nothing itself, though the command first records a merge that the base branch shows and
//! Yard Log does not hold.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::write::ship::{Undropped, drop};
use yardlog::{Actor, YardLog};

use super::change;
use crate::finish::Finished;
use crate::yard::args::CloseArgs;
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::session::carry_on::model_of;
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-close/2";
const OUTCOME: &str = "closed";
const DROPPED: &str = "dropped";

pub fn run(root: &Path, args: CloseArgs) -> Finished {
    let as_json = args.output.json();
    let done = match args.drop.clone() {
        Some(reason) => dropped(root, args, &reason).map(|fields| (DROPPED, fields)),
        // A close stays in its directory: ending the last stage of another worktree never turns
        // it toward the agent's own branch.
        None => change::apply(
            root,
            args.writer,
            args.beyond,
            Follows::Directory,
            |log, agent, at, _| yardlog::write::respond::close(log, agent, at),
        )
        .map(|fields| (OUTCOME, fields)),
    };
    failure::end(SCHEMA, as_json, done, |outcome, fields| {
        if outcome == DROPPED {
            format!(
                "Dropped the Assembly at {}, at revision {}; its Yard Log is closed",
                fields["dropped"]["station"].as_str().unwrap_or_default(),
                fields["revision"]
            )
        } else {
            format!("Closed Yard Log at revision {}", fields["revision"])
        }
    })
}

/// Drops the branch's Assembly for `reason`, as the calling agent at the time the clock gives.
fn dropped(dir: &Path, args: CloseArgs, reason: &str) -> Result<Value, Failure> {
    let named = args.writer.tree.clone();
    let caller = Caller::new(&args.writer.into());
    let dir = target(
        dir,
        named.as_deref(),
        caller.agent.as_ref(),
        Follows::Directory,
    )?;
    let branch = Branch::locate(&dir, args.beyond)?;
    let at = crate::yard::now()?;
    let agent = caller.agent().clone();
    let settler = agent.clone();
    let held = branch.open(at, || Ok(Actor::Agent(settler)))?;
    // The drop itself records the interruption it ends, so that a refused one records nothing.
    branch.refuse_if_merged(&held)?;
    let model = model_of(&agent);
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let facts = (branch.facts(Some(&log), model.clone())).map_err(Unapplied::Failed)?;
        let revision = drop(&mut log, reason, (agent.clone(), at), &facts)
            .map_err(|undropped| Unapplied::Refused(refusal(&log, &undropped)))?;
        let assembly = log.assembly().expect("only an Assembly is dropped");
        let mut given = json!({
            "reason": reason,
            "station": assembly.current().map(|cycle| cycle.station.as_str()),
        });
        if let Some(head) = assembly.dropped.as_ref().and_then(|d| d.head.as_ref()) {
            given["head"] = json!(head);
        }
        Ok((log, (revision, json!({ "dropped": given }))))
    })?;
    let fields = branch.answer(applied)?;
    wrote(caller.agent(), branch.tree(), at);
    Ok(fields)
}

/// The error a drop refused to the Yard Log `log` reports.
fn refusal(log: &YardLog, undropped: &Undropped) -> Value {
    let kind = match undropped {
        Undropped::Plain => "plain",
        Undropped::Ended(_) => return branch::closed(Some(log), &undropped.to_string()),
        Undropped::NoReason => "reason",
    };
    failure::error(kind, &undropped.to_string())
}

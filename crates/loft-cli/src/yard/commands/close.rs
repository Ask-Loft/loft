//! `loft yard close` (the Close Yard Log Feature): marks the branch's Yard Log closed with the
//! Act of the close, withdrawing every open submission; closed Yard Log takes no more writes or
//! answers. With `--drop` and the person's reason it drops the branch's Assembly (the Feature
//! "Drop an Assembly"): the close records the drop with the reason and the branch's head commit,
//! and the cycle the Assembly was in ends as dropped. A drop of a plain Yard Log, or with no
//! reason, is refused and changes nothing. A sub-assembly's drop then drops its main Assembly's
//! task for it, with the reason (the Feature "Ship a split feature").

use std::path::Path;

use serde_json::{Value, json};
use yardlog::Actor;
use yardlog::write::ship::{Undropped, drop};

use super::assembly::ship::told::{self, MainOf, Record};
use super::change;
use crate::finish::Finished;
use crate::yard::args::CloseArgs;
use crate::yard::branch::{self, Branch, Unapplied};
use crate::yard::caller::Caller;
use crate::yard::commands::read::base_facts::Learn;
use crate::yard::failure::{self, Failure};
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
            (args.writer, args.beyond),
            Follows::Directory,
            &Learn::default(),
            |log, agent, at, _| yardlog::write::respond::close(log, agent, at),
        )
        .map(|fields| (OUTCOME, fields)),
    };
    failure::end(SCHEMA, as_json, done, |outcome, fields| {
        if outcome == DROPPED {
            format!(
                "Dropped the Assembly at {} and closed Yard Log at revision {}",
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
    let held = crate::yard::session::carry_on::carry_on(&branch, held, &agent, at)?;
    branch.refuse_if_merged(&held)?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let facts = branch.facts(Some(&log), None).map_err(Unapplied::Failed)?;
        let revision = drop(&mut log, reason, (agent.clone(), at), &facts)
            .map_err(|undropped| Unapplied::Refused(refusal(&undropped)))?;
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
    let mut fields = branch.answer(applied)?;
    wrote(caller.agent(), branch.tree(), at);
    // A sub-assembly's root names its main from its start on, so Yard Log as it was opened names
    // the same main as the drop leaves it.
    if let Some(main) = branch::log_of(&held).and_then(MainOf::of) {
        fields["main"] = told::tell(&branch, main, &Record::Dropped(reason), (&agent, at));
    }
    Ok(fields)
}

fn refusal(undropped: &Undropped) -> Value {
    let kind = match undropped {
        Undropped::Plain => "plain",
        Undropped::Closed => "closed",
        Undropped::NoReason => "reason",
    };
    failure::error(kind, &undropped.to_string())
}

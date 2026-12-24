//! `loft yard assembly ship` (the Feature "Ship a split feature"): a main Assembly ships on its
//! sub-assemblies' merges, with no pull request of its own, where its branch holds no commit its
//! base lacks, each of its sub-assemblies is shipped, its merge recorded in the main, or dropped,
//! and the person approved its ship request. The base is read as git last fetched it, from the
//! remote-tracking branch the local base branch tracks, else from the local base branch. The ship
//! records how each sub-assembly ended, closes Yard Log as shipped and keeps in the home the
//! record of what the Assembly took. An Assembly with no split, a branch that holds a commit its
//! base lacks, a sub-assembly neither shipped nor dropped and a ship request not approved are each
//! refused, by name, and change no file. A sub-assembly's merge and drop reach its main through
//! [`told`], and its main's agent records its merge through [`from_main`].

pub mod from_main;
pub mod told;

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::record::assembly::Commit;
use yardlog::write::split::{self, Unshippable};
use yardlog::{Actor, YardLog};
use yardlog_store::Held;

use super::shipped;
use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, Writer};
use crate::yard::branch::{self, Branch, Unapplied, log_of};
use crate::yard::caller::Caller;
use crate::yard::commands::read::page_line;
use crate::yard::failure::{self, Failure};
use crate::yard::page::render_assembly::split_shipped;
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-ship/1";
const OUTCOME: &str = "shipped";

#[derive(Args)]
pub struct ShipArgs {
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: ShipArgs) -> Finished {
    let as_json = args.output.json();
    let shipped = attempt(root, args).map(|fields| (OUTCOME, fields));
    failure::end(SCHEMA, as_json, shipped, |_, fields| {
        let subs = fields["shipped"]["subAssemblies"]
            .as_array()
            .map_or(0, Vec::len);
        format!(
            "Shipped the main Assembly on its {subs} sub-assemblies' merges, with no pull request \
             of its own; {}",
            page_line(&fields["page"])
        )
    })
}

fn attempt(dir: &Path, args: ShipArgs) -> Result<Value, Failure> {
    let caller = Caller::new(&args.writer.clone().into());
    let dir = &target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, args.beyond)?;
    let agent = caller.agent().clone();
    let at = crate::yard::now()?;
    let settler = agent.clone();
    let held = branch.open(at, || Ok(Actor::Agent(settler)))?;
    branch.refuse_if_merged(&held)?;
    let ahead = ahead(&branch, &held)?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or_else(|| Unapplied::Refused(vec![branch::absent()]))?;
        let facts = branch.facts(Some(&log), None).map_err(Unapplied::Failed)?;
        let revision = split::ship(&mut log, ahead.as_deref(), &facts, (&agent, at))
            .map_err(|refused| Unapplied::Refused(refused.iter().map(refusal).collect()))?;
        let given = shipped_fields(&log);
        Ok((log, (revision, given)))
    })?;
    let (revision, given) = match applied {
        Ok(applied) => applied,
        Err(errors) => return Err(branch.refused(&branch.store.read()?, errors)),
    };
    wrote(&agent, branch.tree(), at);
    shipped::keep(&branch.store);
    let mut fields = branch.fields(revision);
    if let (Some(fields), Value::Object(given)) = (fields.as_object_mut(), given) {
        fields.extend(given);
    }
    Ok(fields)
}

/// The commits the branch holds that its base, as git last fetched it, lacks, where Yard Log as it
/// is `held` is an Assembly's; none where git cannot tell them. Any other Yard Log is refused
/// before they matter, so none are asked for it.
fn ahead(branch: &Branch, held: &Held) -> Result<Option<Vec<Commit>>, Failure> {
    match log_of(held).filter(|log| log.assembly().is_some()) {
        Some(log) => Ok(branch.git.ahead_of(branch.tree(), &log.root.base)?),
        None => Ok(Some(Vec::new())),
    }
}

/// The Assembly whose Yard Log is `log`, as a record of its line leaves it: its key, the short
/// form of it, and its state.
pub(super) fn left(log: &YardLog) -> Value {
    let state = yardlog::assembly::standing::standing(log, false)
        .map_or("at work", |standing| standing.state.as_str());
    json!({
        "key": log.root.key.to_string(),
        "short": log.root.key.short(),
        "state": state,
    })
}

/// The Assembly as the ship leaves it ([`left`]), and its ship on its sub-assemblies' merges.
fn shipped_fields(log: &YardLog) -> Value {
    let assembly = log.assembly().expect("only an Assembly ships");
    let mut shipped = assembly.shipped.as_ref().map(split_shipped);
    if let Some(Value::Object(fields)) = &mut shipped {
        fields.remove("act");
    }
    json!({ "assembly": left(log), "shipped": shipped })
}

fn refusal(why: &Unshippable) -> Value {
    let kind = match why {
        Unshippable::Plain => "plain",
        Unshippable::Shipped => "shipped",
        Unshippable::Dropped => "dropped",
        Unshippable::Closed => "closed",
        Unshippable::Unsplit => "split",
        Unshippable::Unapproved => "gate",
        Unshippable::Ahead { .. } => "ahead",
        Unshippable::Unfetched { .. } => "base",
        Unshippable::Unfinished { .. } => "sub-assembly",
    };
    failure::error(kind, &why.to_string())
}

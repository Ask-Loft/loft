//! `loft yard assembly part` (the Feature "Write a sub-assembly's part onto its tree"): a
//! sub-assembly at Specify takes its part of its main Assembly's approved spec diff onto its own
//! tree. Each node of the part comes as the main's `spec/` holds it at the commit of the main's
//! branch that holds the approved spec diff's state root, and every other node as the base, as git
//! last fetched it, holds it, so that a `spec-change` view recorded next holds the part and nothing
//! else. A tree that holds the part already is left as it is. The tree is read before anything
//! else, then the branch's Yard Log and the main's; a branch whose Yard Log is no sub-assembly's,
//! a sub-assembly at another station, a main no worktree holds, one whose spec diff is not
//! approved and one whose branch holds that state root in no commit are refused, changing no file.
//! It writes `spec/` through one journaled save, and nothing to Yard Log.

use std::collections::BTreeSet;
use std::path::Path;

use clap::Args;
use loftspec_store::DocumentStore;
use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::parts::{self, Untaken};
use yardlog::record::line::SPECIFY;
use yardlog_store::Held;

use crate::finish::Finished;
use crate::out::format::Output;
use crate::stop::Stop;
use crate::tree::compare::part::{self as compare, Named};
use crate::tree::opened;
use crate::yard::args::{Beyond, Runner};
use crate::yard::branch::Branch;
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::session::guard::pinned;
use crate::yard::working_tree::{Follows, target};

pub const SCHEMA: &str = "loft-yard-assembly-part/1";
const WRITTEN: &str = "written";
const UNCHANGED: &str = "unchanged";
const ONLY_A_SUB_ASSEMBLY: &str = "only a sub-assembly takes a part of its main Assembly's \
     approved spec diff";

#[derive(Args)]
pub struct PartArgs {
    #[command(flatten)]
    pub agent: Runner,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: PartArgs) -> Finished {
    let as_json = args.output.json();
    failure::end(SCHEMA, as_json, attempt(root, args), |outcome, fields| {
        let count = |list: &str| fields[list].as_array().map_or(0, Vec::len);
        if outcome == UNCHANGED {
            "The tree holds the sub-assembly's part already: no file changed".to_owned()
        } else {
            format!(
                "Wrote the sub-assembly's part onto the tree: {} nodes written, {} removed",
                count("written"),
                count("removed")
            )
        }
    })
}

/// The part of the sub-assembly on the branch the agent's working tree, or `dir`, is on, written
/// onto that tree.
fn attempt(dir: &Path, args: PartArgs) -> Result<(&'static str, Value), Failure> {
    let caller = Caller::new(&args.agent);
    let dir = target(
        dir,
        args.agent.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    // The tree is read first, so that a tree that does not read is named before git is asked.
    opened::document(&dir).map_err(Failure::Stopped)?;
    let branch = Branch::locate(&dir, args.beyond)?;
    let held = branch.store.read()?;
    let refuse =
        |kind: &str, message: &str| branch.refused(&held, vec![failure::error(kind, message)]);
    let log = match &held {
        Held::Log(log) => log,
        Held::Newer(_) | Held::Absent => {
            let why = format!("the branch has no Yard Log of an Assembly: {ONLY_A_SUB_ASSEMBLY}");
            return Err(refuse("absent", &why));
        }
    };
    if !log.is_sub_assembly() {
        let what = if log.assembly().is_some() {
            "a main"
        } else {
            "a plain"
        };
        let why = format!("the branch's Yard Log is {what} one: {ONLY_A_SUB_ASSEMBLY}");
        return Err(refuse("sub-assembly", &why));
    }
    at_specify(log).map_err(|why| refuse("station", &why))?;
    let (main_on, main) = branch.main_of(log).map_err(|why| refuse("main", &why))?;
    let taken = parts::taken(&main, log).map_err(|why| refuse("part", &said(&why)))?;
    let (on, root) = (&main.root.branch, taken.state_root);
    let commit = match pinned::holding(&main_on, &main.root.base, root) {
        Ok(Some(commit)) => commit,
        Ok(None) => return Err(refuse("unheld", &unheld(on, root))),
        Err(why) => {
            return Err(refuse(
                "git",
                &format!("git could not search `{on}`: {why}"),
            ));
        }
    };
    let fetched = (branch.git.fetched_base(&dir, &log.root.base))
        .map_err(|error| refuse("git", &error.to_string()))?;
    let keys: BTreeSet<_> = taken.part.nodes.iter().map(|node| node.key).collect();
    let given =
        compare::given(&dir, (&fetched, &commit), &keys).map_err(|why| refuse("part", &why))?;
    let mut fields = branch.fields(log.root.revision);
    fields["commit"] = json!(commit);
    fields["stateRoot"] = json!(root);
    let Some(mut given) = given else {
        fields["written"] = json!([]);
        fields["removed"] = json!([]);
        return Ok((UNCHANGED, fields));
    };
    given
        .store
        .save(&given.document)
        .map_err(|error| Failure::Stopped(Stop::from(error)))?;
    fields["written"] = listed(&given.written);
    fields["removed"] = listed(&given.removed);
    Ok((WRITTEN, fields))
}

/// Refuses a sub-assembly that stands at a station other than Specify, naming it.
fn at_specify(log: &YardLog) -> Result<(), String> {
    let station = (log.assembly().and_then(|assembly| assembly.current()))
        .map(|cycle| cycle.station.as_str().to_owned());
    match station.as_deref() {
        Some(SPECIFY) => Ok(()),
        Some(station) => Err(format!(
            "the sub-assembly stands at `{station}`, and takes its part at Specify alone"
        )),
        None => Err(
            "the sub-assembly stands at no station, and takes its part at Specify \
                     alone"
                .to_owned(),
        ),
    }
}

/// What a sub-assembly that takes no part from its main says.
fn said(why: &Untaken) -> String {
    match why {
        Untaken::Unapproved { branch } => format!(
            "the part waits on the person's approval in the main: the main Assembly on \
             `{branch}` has no spec diff approved since it last went back to Intent or Specify"
        ),
        other => other.to_string(),
    }
}

/// What a sub-assembly whose main's branch holds the approved state in no commit says.
fn unheld(branch: &str, state_root: &str) -> String {
    format!(
        "no commit of the main's branch `{branch}` since its merge base with its base holds the \
         state root `{state_root}` of the main Assembly's approved spec diff: the part is written \
         once the main commits its `spec/` at that state"
    )
}

/// Each node by its key, its kind and its name.
fn listed(nodes: &[Named]) -> Value {
    let nodes = nodes
        .iter()
        .map(|node| json!({"key": node.key.to_string(), "kind": node.kind, "name": node.name}));
    Value::Array(nodes.collect())
}

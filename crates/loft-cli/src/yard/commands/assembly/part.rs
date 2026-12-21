//! A sub-assembly's part of its main Assembly's approved spec diff (the Feature "Accept a
//! sub-assembly's part in its main"). The main's Yard Log is the one whose key the sub-assembly's
//! root names, found whole in the worktree on the main's branch; its approved spec diff gives the
//! part, the commit it was pinned at and the person's approval. A sub-assembly's `spec-change`
//! view recorded at Specify is compared with that part: where it holds the part and nothing else,
//! the gate spec approved passes by that approval; else the comparison names each node that
//! differs, and says that a change of the part goes through the main's Specify. The view's report
//! records the comparison, so that a read gives it without the main.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::HeldPart;
use yardlog::assembly::parts;
use yardlog::{Handle, YardLog};
use yardlog_store::Held;

use crate::yard::branch::Branch;
use crate::yard::page::views::part::{self as compare, Differing};

/// What a sub-assembly says, after the nodes that differ, of a view that does not hold its part.
const GOES_THROUGH_THE_MAIN: &str = "The view does not hold the sub-assembly's part of the main \
     Assembly's approved spec diff alone, so the gate spec approved stays unpassed. Bring each node \
     of the part onto the branch as the main's approved spec diff has it, leave every other node \
     as the base holds it, and record the view again. A change of the part goes through the \
     main's Specify: ask the person to send the main Assembly back to Specify and approve its \
     revised spec diff there.";

/// The Yard Log of the main Assembly of the sub-assembly whose Yard Log is `log`, on `branch`,
/// whole, as the worktree on the main's branch holds it; or why there is none.
///
/// # Errors
///
/// `log` names no main, no worktree holds the main's Yard Log, or it does not read.
pub fn main_of(branch: &Branch, log: &YardLog) -> Result<YardLog, String> {
    let key = (log.root.parent)
        .filter(|parent| parent.task.is_some())
        .map(|parent| parent.key)
        .ok_or_else(|| "Yard Log names no main Assembly".to_owned())?;
    match branch.store.main_by_key(&branch.git, key) {
        Ok(Some((_, Held::Log(main)))) => Ok(*main),
        Ok(Some((_, Held::Newer(format)))) => Err(format!(
            "the main Assembly's Yard Log, {key}, is `{format}`, newer than this `loft` reads"
        )),
        Ok(Some((_, Held::Absent)) | None) => Err(format!(
            "no worktree holds the main Assembly's Yard Log, {key}: the sub-assembly reads its part \
             from the worktree on the main's branch"
        )),
        Err(error) => Err(format!(
            "the main Assembly's Yard Log, {key}, cannot be read: {error}"
        )),
    }
}

/// A sub-assembly's `spec-change` view compared with its part.
pub struct Checked {
    /// The comparison as the write's result and the view's report give it: whether the view
    /// holds the part, each node that differs, and what the sub-assembly says of it.
    pub said: Value,
    /// The view, where it holds the part, with the person's approval of the main's spec diff.
    pub held: Option<HeldPart>,
}

/// The `spec-change` view `view` that the sub-assembly whose Yard Log is `log`, on `branch`,
/// records of the tree under `tree`, compared with its part: the part as its main's approved spec
/// diff has it, the rest as the revision `base` holds it.
pub fn check(
    branch: &Branch,
    log: &YardLog,
    (tree, base): (&Path, &str),
    view: &Handle,
) -> Checked {
    let main = match main_of(branch, log) {
        Ok(main) => main,
        Err(why) => return unchecked(&why),
    };
    let taken = match parts::taken(&main, log) {
        Ok(taken) => taken,
        Err(why) => return unchecked(&why.to_string()),
    };
    let Some(commit) = taken.commit else {
        return unchecked(
            "the main Assembly's approved spec diff was pinned at no commit, so its part cannot be \
             read: the main records its view again once its `spec/` is committed",
        );
    };
    let keys: BTreeSet<_> = taken.part.nodes.iter().map(|node| node.key).collect();
    match compare::differing(tree, (base, commit), &keys) {
        Err(why) => unchecked(&why),
        Ok(differs) if differs.is_empty() => Checked {
            said: json!({ "holds": true }),
            held: Some(HeldPart {
                view: view.clone(),
                accepted: taken.accepted,
            }),
        },
        Ok(differs) => Checked {
            said: json!({
                "holds": false,
                "differs": differs.iter().map(differing).collect::<Vec<_>>(),
                "says": GOES_THROUGH_THE_MAIN,
            }),
            held: None,
        },
    }
}

/// A comparison that could not be made, saying why.
fn unchecked(why: &str) -> Checked {
    Checked {
        said: json!({
            "holds": false,
            "says": format!(
                "The view was not compared with the sub-assembly's part, so the gate spec approved \
                 stays unpassed: {why}"
            ),
        }),
        held: None,
    }
}

fn differing(node: &Differing) -> Value {
    json!({
        "key": node.key.to_string(),
        "kind": node.kind,
        "name": node.name,
        "how": node.how.as_str(),
    })
}

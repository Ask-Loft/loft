//! A sub-assembly's part of its main Assembly's approved spec diff (the Feature "Accept a
//! sub-assembly's part in its main"). The main's Yard Log is the one whose key the sub-assembly's
//! root names, found whole in the worktree on the main's branch; its approved spec diff gives the
//! part, the state root it was pinned at and the person's approval, and the main's `spec/` at the
//! commit of the main's branch that holds that state root gives each node of the part. A
//! sub-assembly's `spec-change` view recorded at Specify is compared with that part: where it
//! holds the part and nothing else, the gate spec approved passes by that approval; else the
//! comparison names each node that differs, and says that a change of the part goes through the
//! main's Specify. While no commit of the main's branch holds that state root, nothing is
//! compared, and the comparison says so. The view's report records the comparison, so that a read
//! gives it without the main. `loft yard assembly part` writes the part onto the tree ([`take`]).

pub mod take;

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::{Value, json};
use yardlog::assembly::HeldPart;
use yardlog::assembly::parts;
use yardlog::{Handle, YardLog};

use crate::tree::compare::part::{self as compare, Differing};
use crate::yard::branch::Branch;
use crate::yard::session::guard::pinned;

/// What a sub-assembly says, after the nodes that differ, of a view that does not hold its part.
const GOES_THROUGH_THE_MAIN: &str = "The view does not hold the sub-assembly's part of the main \
     Assembly's approved spec diff alone, so the gate spec approved stays unpassed. Write the part \
     onto the tree with `loft yard assembly part`, which brings each node of the part as the \
     main's approved spec diff has it and leaves every other node as the base holds it, and \
     record the view again. A change of the part goes through the \
     main's Specify: ask the person to send the main Assembly back to Specify and approve its \
     revised spec diff there.";

/// A sub-assembly's `spec-change` view compared with its part.
pub struct Checked {
    /// The comparison as the write's result and the view's report give it: whether the view
    /// holds the part, each node that differs, and what the sub-assembly says of it.
    pub said: Value,
    /// The view, where it holds the part, with the person's approval of the main's spec diff.
    pub held: Option<HeldPart>,
}

/// The `spec-change` view `view` that the sub-assembly whose Yard Log is `log` records of the tree
/// under `tree`, compared with its part: the part as the main's `spec/` holds it at the commit of
/// the main's branch that holds its approved spec diff's state root, the rest as the revision
/// `base` holds it. `main` is the main's branch and Yard Log as the sub-assembly's branch found
/// them, or why it found none.
pub fn check(
    main: &Result<(Branch, YardLog), String>,
    log: &YardLog,
    (tree, base): (&Path, &str),
    view: &Handle,
) -> Checked {
    let (main_on, main) = match main {
        Ok(main) => main,
        Err(why) => return unchecked(why),
    };
    let taken = match parts::taken(main, log) {
        Ok(taken) => taken,
        Err(why) => return unchecked(&why.to_string()),
    };
    let (on, root) = (&main.root.branch, taken.state_root);
    let commit = match pinned::holding(main_on, &main.root.base, root) {
        Ok(Some(commit)) => commit,
        Ok(None) => return unheld(on, root),
        Err(why) => {
            return unchecked(&format!(
                "git could not search the main's branch `{on}` for the commit that holds the \
                 state root `{root}` of its approved spec diff: {why}. Record the view again once \
                 git can."
            ));
        }
    };
    let keys: BTreeSet<_> = taken.part.nodes.iter().map(|node| node.key).collect();
    match compare::differing(tree, (base, &commit), &keys) {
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

/// The comparison not made while no commit of the main's branch `branch` holds the state root
/// `state_root` of the main's approved spec diff, saying so, with no node named as differing.
fn unheld(branch: &str, state_root: &str) -> Checked {
    Checked {
        said: json!({
            "holds": false,
            "says": format!(
                "No commit of the main's branch `{branch}` holds the state root `{state_root}` of \
                 the main Assembly's approved spec diff, so the part cannot be read there and the \
                 gate spec approved stays unpassed. Once the main commits its `spec/` at that \
                 state, record the view again: the part is compared then, with no new approval. \
                 Where the main's branch moved past that state, as after a rebase that brought a \
                 change of `spec/` from the base, ask the person to send the main Assembly back to \
                 Specify and approve its spec diff again."
            ),
        }),
        held: None,
    }
}

/// A comparison that could not be made, saying why.
pub fn unchecked(why: &str) -> Checked {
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

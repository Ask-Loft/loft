//! What a read gives of an Assembly following its base (the Feature "Follow the base"): where its
//! branch stands against its base ([`super::behind`]), which the agent's read gives, and that the
//! base moved by each recorded merge of a sub-assembly of its main, which the page's read gives
//! too. A main Assembly's Yard Log records each such merge; a sub-assembly at work reads them from
//! its main's Yard Log, in the worktree on the main's branch, and passes over its own. Each merge
//! is given until the branch's merge base with its base, as git last fetched it, holds its commit,
//! whether or not git has fetched the merge. Nothing is fetched.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::record::assembly::{Move, Moved};
use yardlog_store::Held;

use crate::yard::branch::{Branch, log_of};
use crate::yard::page::render_assembly::named_sub;

/// What a read gives of an Assembly following its base: where its branch stands, and the merges
/// that moved its base.
#[derive(Debug, Default)]
pub struct Following {
    behind: Option<Value>,
    moved: Option<Value>,
}

impl Following {
    /// What `branch`'s Yard Log, as it is `held`, gives of its base; where the branch stands only
    /// where `position` asks for it.
    pub fn of(branch: &Branch, held: &Held, position: bool) -> Self {
        let Some(log) = log_of(held).filter(|log| !log.is_closed()) else {
            return Self::default();
        };
        let Some(assembly) = log.assembly() else {
            return Self::default();
        };
        let at_work = assembly.dropped.is_none() && !assembly.merge_recorded();
        let main = log.is_sub_assembly().then(|| branch.main_of(log));
        let (tree, base) = (branch.tree(), log.root.base.as_str());
        let fork = (position && at_work)
            .then(|| branch.git.behind(tree, base).ok().flatten())
            .flatten();
        let recorded = match &main {
            None => assembly.moves.iter().collect(),
            Some(Ok(main)) if at_work => siblings(main, log),
            Some(_) => Vec::new(),
        };
        let merge_base = match &fork {
            Some(fork) => Some(fork.merge_base.clone()),
            None if !recorded.is_empty() => (branch.git.behind(tree, base).ok())
                .flatten()
                .map(|fork| fork.merge_base),
            None => None,
        };
        let merges: Vec<Value> = (recorded.into_iter())
            .filter(|moved| !held_by(branch, moved, merge_base.as_deref()))
            .map(merge)
            .collect();
        let given = match &main {
            None => (!merges.is_empty()).then(|| json!({ "merges": merges })),
            Some(found) if at_work => Some(json!({
                "main": found_main(log, found),
                "merges": merges,
            })),
            Some(_) => None,
        };
        let split = match &main {
            Some(found) => found.as_ref().ok(),
            None => is_main(log).then_some(log),
        };
        let behind = fork.map(|fork| {
            let own_main = main.as_ref().and_then(|found| found.as_ref().ok());
            super::behind::behind(branch, log, (split, own_main), &fork)
        });
        Self {
            behind,
            moved: given,
        }
    }

    /// The merges that moved the base, where a read gives any, as the briefing names them.
    pub const fn moved(&self) -> Option<&Value> {
        self.moved.as_ref()
    }

    /// Puts what it gives into the Assembly of a read's `fields`.
    pub fn put(self, fields: &mut Value) {
        let Some(assembly) = fields["yardLog"].get_mut("assembly") else {
            return;
        };
        if let Some(behind) = self.behind {
            assembly["behind"] = behind;
        }
        if let Some(moved) = self.moved {
            assembly["baseMoved"] = moved;
        }
    }
}

/// Whether the Assembly whose Yard Log is `log` is a main whose approved spec diff gives its
/// sub-assemblies their parts.
fn is_main(log: &YardLog) -> bool {
    yardlog::assembly::parts::approved(log, &BTreeSet::new()).is_some()
}

/// The merges of the sub-assemblies of the main whose Yard Log is `main` but the one whose Yard
/// Log is `sub`.
fn siblings<'a>(main: &'a YardLog, sub: &YardLog) -> Vec<&'a Move> {
    let assembly = main.assembly().into_iter();
    (assembly.flat_map(|assembly| &assembly.moves))
        .filter(|moved| {
            let Moved::Merged { sub: merged, .. } = &moved.how;
            merged.key != Some(sub.root.key)
        })
        .collect()
}

/// Whether the branch's merge base with its base holds the commit of `moved`; no where there is
/// no merge base, or git cannot say.
fn held_by(branch: &Branch, moved: &Move, merge_base: Option<&str>) -> bool {
    let Moved::Merged { commit, .. } = &moved.how;
    merge_base.is_some_and(|merge_base| {
        (branch.git.holds_commit(branch.tree(), commit, merge_base)).unwrap_or(false)
    })
}

/// A merge that moved the base, by the merged sub-assembly and its merge commit.
fn merge(moved: &Move) -> Value {
    let Moved::Merged { sub, commit } = &moved.how;
    json!({ "subAssembly": named_sub(sub), "commit": commit })
}

/// The main Assembly of the sub-assembly whose Yard Log is `log`: its key, and its branch where
/// the worktree on it holds its Yard Log, or why it was not found.
fn found_main(log: &YardLog, found: &Result<YardLog, String>) -> Value {
    let key = log.root.parent.map(|parent| parent.key.to_string());
    match found {
        Ok(main) => json!({ "key": key, "found": true, "branch": main.root.branch }),
        Err(why) => json!({ "key": key, "found": false, "why": why }),
    }
}

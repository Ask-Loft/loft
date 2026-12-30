//! What a read gives of an Assembly following its base (the Feature "Follow the base"): where its
//! branch stands against its base ([`super::behind`]), and that the base moved by each recorded
//! merge of a sub-assembly of its main; the agent's read and the page's read of the tree's own
//! branch give both (the Feature "See a split feature"). A main Assembly's Yard Log records each such merge; a sub-assembly at work reads them from
//! its main's Yard Log, in the worktree on the main's branch, and passes over its own. Each merge
//! is given until the branch's merge base with its base, as git last fetched it, holds its commit,
//! whether or not git has fetched the merge. Nothing is fetched.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::ended;
use yardlog::record::assembly::Move;
use yardlog_store::Held;

use crate::yard::branch::{Branch, log_of};
use crate::yard::page::render_assembly::named_sub;
use crate::yard::session::guard::{Against, FoundMain};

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
        let at_work = !ended(assembly, false);
        // A sub-assembly that ended gives neither, so its main is not looked up.
        if log.is_sub_assembly() && !at_work {
            return Self::default();
        }
        let against = Against::new(branch, log);
        let main = against.main();
        let recorded = match main {
            None => assembly.moves.iter().collect(),
            Some(Ok((_, main))) => siblings(main, log),
            Some(Err(_)) => Vec::new(),
        };
        let (tree, base) = (branch.tree(), log.root.base.as_str());
        // git is asked where the branch stands once: whole where the read gives it, else only its
        // merge base, where a recorded merge is to be held against it.
        let (fork, merge_base) = if position && at_work {
            let fork = branch.git.behind(tree, base).ok().flatten();
            let merge_base = fork.as_ref().map(|fork| fork.merge_base.clone());
            (fork, merge_base)
        } else if recorded.is_empty() {
            (None, None)
        } else {
            let found = branch.git.fetched_merge_base(tree, base).ok().flatten();
            (None, found.map(|(_, left)| left))
        };
        let merges: Vec<Value> = (recorded.into_iter())
            .filter(|moved| !held_by(branch, moved, merge_base.as_deref()))
            .map(merge)
            .collect();
        let given = match main {
            None => (!merges.is_empty()).then(|| json!({ "merges": merges })),
            Some(found) => Some(json!({
                "main": found_main(log, found),
                "merges": merges,
            })),
        };
        let behind = fork.map(|fork| super::behind::behind(&against, &fork));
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

/// The merges of the sub-assemblies of the main whose Yard Log is `main` but the one whose Yard
/// Log is `sub`.
fn siblings<'a>(main: &'a YardLog, sub: &YardLog) -> Vec<&'a Move> {
    let assembly = main.assembly().into_iter();
    (assembly.flat_map(|assembly| &assembly.moves))
        .filter(|moved| moved.sub.key != Some(sub.root.key))
        .collect()
}

/// Whether the branch's merge base with its base holds the commit of `moved`: git is not asked
/// where it is that commit. No where there is no merge base, or git cannot say.
fn held_by(branch: &Branch, moved: &Move, merge_base: Option<&str>) -> bool {
    merge_base.is_some_and(|merge_base| {
        merge_base == moved.commit
            || (branch
                .git
                .holds_commit(branch.tree(), &moved.commit, merge_base))
            .unwrap_or(false)
    })
}

/// A merge that moved the base, by the merged sub-assembly and its merge commit.
fn merge(moved: &Move) -> Value {
    json!({ "subAssembly": named_sub(&moved.sub), "commit": moved.commit })
}

/// The main Assembly of the sub-assembly whose Yard Log is `log`: its key, and its branch where
/// the worktree on it holds its Yard Log, or why it was not found.
fn found_main(log: &YardLog, found: &FoundMain) -> Value {
    let key = log.main_ref().map(|main| main.key.to_string());
    match found {
        Ok((_, main)) => json!({ "key": key, "found": true, "branch": main.root.branch }),
        Err(why) => json!({ "key": key, "found": false, "why": why }),
    }
}

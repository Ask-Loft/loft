//! Where an Assembly's branch stands against its base, as `loft yard read` gives it (the Feature
//! "Follow the base"): the base as git last fetched it, from the remote-tracking branch the local
//! base branch tracks, else the local base branch, with its tip and the branch's merge base with
//! it; the move, the commits from that merge base to the tip; and what the move touches, each file
//! it changes and each spec node it changes, by comparing `spec/` at the merge base and at the
//! tip, each marked where it touches the Assembly. Nothing is fetched, and where git fails or the
//! base shares no history with the branch, the read gives no such position. A move of the base is
//! measured so for the holds a write, an answer and a pull request's record are held to too
//! ([`super::base_facts`]).

use std::cell::OnceCell;
use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::standing::behind::{HeldTo, MovedNode, Touches, touches};
use yardlog::assembly::{gates, reach};
use yardlog::record::assembly::Commit;
use yardlog::record::body::{Touched, TouchedNode};
use yardlog::record::line::{GateId, SPEC_APPROVED};
use yardlog::{Key, YardLog};
use yardlog_store::base::Behind;

use super::pinned;
use crate::tree::compare::{moved, part};
use crate::yard::branch::Branch;
use crate::yard::page::render_spec_diff;

/// What a move of an Assembly's base is measured against: the branch, the Assembly's Yard Log, and
/// its main's branch and Yard Log where it is a sub-assembly, looked up once, where a step of the
/// command first needs them, so that the steps of one command share the lookup.
pub struct Against<'a> {
    branch: &'a Branch,
    log: &'a YardLog,
    main: OnceCell<Option<FoundMain>>,
}

/// The main Assembly's branch and Yard Log, as a sub-assembly's branch finds them, or why it found
/// none.
type FoundMain = Result<(Branch, YardLog), String>;

/// A move of the base, measured: the files its commits change, the spec nodes it changes, why
/// `spec/` was not compared where it was not, and what of it touches the Assembly.
pub struct Measured {
    files: BTreeSet<String>,
    nodes: Vec<MovedNode>,
    uncompared: Option<String>,
    touches: Touches,
}

impl Measured {
    /// What of the move touches the Assembly, each node by its key, its kind and its name.
    pub fn touched(&self) -> Touched {
        Touched {
            files: self.touches.files.iter().cloned().collect(),
            nodes: (self.nodes.iter())
                .filter(|node| self.touches.nodes.contains(&node.key))
                .map(|node| TouchedNode {
                    key: node.key,
                    kind: node.kind.clone(),
                    name: node.name.clone(),
                })
                .collect(),
        }
    }
}

/// Whether the Assembly whose Yard Log is `log` is a main whose approved spec diff gives its
/// sub-assemblies their parts: one whose split the person approved a spec diff for, and not only
/// agreed.
fn parts_approved(log: &YardLog) -> bool {
    yardlog::assembly::parts::approved(log, &BTreeSet::new()).is_some()
}

impl<'a> Against<'a> {
    /// What a move of the base of the Assembly whose Yard Log is `log`, on `branch`, is measured
    /// against; its main's Yard Log is looked up where a step first needs it.
    pub const fn new(branch: &'a Branch, log: &'a YardLog) -> Self {
        Self {
            branch,
            log,
            main: OnceCell::new(),
        }
    }

    /// The branch the Assembly is on.
    pub const fn branch(&self) -> &'a Branch {
        self.branch
    }

    /// The Assembly's Yard Log.
    pub const fn log(&self) -> &'a YardLog {
        self.log
    }

    /// The main Assembly's branch and Yard Log, as the branch finds them, or why it found none;
    /// none where the Assembly is no sub-assembly.
    pub fn main_on(&self) -> Option<Result<(&Branch, &YardLog), &str>> {
        let found = || (self.log.is_sub_assembly()).then(|| self.branch.main_of(self.log));
        let found = self.main.get_or_init(found).as_ref()?;
        Some(match found {
            Ok((branch, log)) => Ok((branch, log)),
            Err(why) => Err(why.as_str()),
        })
    }

    /// The main Assembly's Yard Log, as the branch finds it, or why it found none; none where the
    /// Assembly is no sub-assembly.
    pub fn main(&self) -> Option<Result<&YardLog, &str>> {
        self.main_on().map(|found| found.map(|(_, log)| log))
    }

    /// The main Assembly's Yard Log, where the branch found one.
    fn found_main(&self) -> Option<&YardLog> {
        self.main()?.ok()
    }

    /// The branch and the Yard Log whose approved spec diff gives the split: the main's for a
    /// sub-assembly, and its own for a main whose split the person approved.
    fn split(&self) -> Option<(&Branch, &YardLog)> {
        match self.main_on() {
            Some(found) => found.ok(),
            None => parts_approved(self.log).then_some((self.branch, self.log)),
        }
    }

    /// What the Assembly holds to against a move of its base: the files the branch's own commits
    /// since `merge_base` change, the nodes its spec diff adds, changes or removes, and those its
    /// answer to the intent names.
    pub fn held_to(&self, merge_base: &str) -> HeldTo {
        HeldTo {
            files: own_files(self.branch, merge_base),
            diff: render_spec_diff::node_keys(self.log),
            named: self.named(),
            as_approved: BTreeSet::new(),
            every_node: false,
        }
    }

    /// What the Assembly holds to against a rebase: the nodes its approved spec diff adds, changes
    /// or removes, none before one is approved, and those its answer to the intent names; no file.
    pub fn approved_to(&self) -> HeldTo {
        let approved = render_spec_diff::approved_nodes(self.log)
            .into_iter()
            .collect();
        HeldTo {
            files: BTreeSet::new(),
            diff: gates::latest_pin(self.log).map(|_| approved),
            named: self.named(),
            as_approved: BTreeSet::new(),
            every_node: false,
        }
    }

    /// The nodes the Assembly's answer to the intent names: its share of its main's, for a
    /// sub-assembly.
    fn named(&self) -> BTreeSet<Key> {
        match self.found_main() {
            Some(main) => yardlog::assembly::parts::named_for(main, self.log),
            None => render_spec_diff::answer_names(self.log),
        }
    }

    /// The move of the base from the commit `from` to the commit `to`, whose commits are
    /// `commits`, measured against what the Assembly holds to, `held`: a node that stands at `to`
    /// as the approved spec diff of the split has it touches nothing, and any other touches a main
    /// that awaits a sub-assembly's part. The split and the sub-assemblies' Yard Logs are read only
    /// where the move changes a node.
    pub fn measure(&self, (from, to): (&str, &str), commits: &[Commit], held: HeldTo) -> Measured {
        let files: BTreeSet<String> = (commits.iter())
            .flat_map(|commit| &commit.files)
            .map(|file| file.path.clone())
            .collect();
        let (nodes, uncompared) = if commits.is_empty() {
            (Vec::new(), None)
        } else {
            match moved::moved(self.branch.tree(), (from, to)) {
                Ok(nodes) => (nodes, None),
                Err(why) => (Vec::new(), Some(why)),
            }
        };
        let split = (!nodes.is_empty()).then(|| self.split()).flatten();
        let held = HeldTo {
            as_approved: split.map_or_else(BTreeSet::new, |split| {
                as_approved((self.branch, split), &nodes, to)
            }),
            every_node: !nodes.is_empty() && self.awaits_a_part(),
            ..held
        };
        let touches = touches(files.iter().map(String::as_str), &nodes, &held);
        Measured {
            files,
            nodes,
            uncompared,
            touches,
        }
    }

    /// Whether the Assembly is a main whose split holds a sub-assembly, neither shipped nor
    /// dropped as the main records it (a sub-assembly's drop drops its main's task), that has not
    /// passed its gate spec approved: one not started, one no worktree on its branch holds, or one
    /// whose Yard Log records no pass. A rebase onto a move that changes a node otherwise than the
    /// main's approved spec diff has it would leave that sub-assembly's part on no commit of the
    /// main's branch.
    fn awaits_a_part(&self) -> bool {
        let Ok(gate) = GateId::parse(SPEC_APPROVED) else {
            return false;
        };
        if self.log.is_sub_assembly() || !parts_approved(self.log) {
            return false;
        }
        (reach::unshipped(self.log).into_iter()).any(|sub| {
            (sub.started.as_ref()).is_none_or(|started| {
                !(self.branch.sub_assembly(started, None))
                    .is_ok_and(|(_, log)| gates::passed(&log, &gate))
            })
        })
    }
}

/// Where the branch of the Assembly `against` measures stands against its base, as the branch's
/// git last fetched it, `fork`. A base that holds no commit since the merge base moved nothing, so
/// nothing of what the Assembly holds to is read.
pub fn behind(against: &Against<'_>, fork: &Behind) -> Value {
    let tip = fork.tip.as_str();
    let mut given = json!({
        "base": fork.base,
        "tip": tip,
        "mergeBase": fork.merge_base,
        "level": fork.commits.is_empty(),
        "commits": fork.commits.iter().map(|commit| json!({
            "hash": commit.hash,
            "subject": commit.subject,
        })).collect::<Vec<_>>(),
    });
    if fork.commits.is_empty() {
        given["files"] = json!([]);
        given["nodes"] = json!([]);
        given["touches"] = json!(false);
        return given;
    }
    let held = against.held_to(&fork.merge_base);
    let measured = against.measure((&fork.merge_base, tip), &fork.commits, held);
    let touched = &measured.touches;
    given["files"] = (measured.files.iter())
        .map(|path| json!({ "path": path, "touches": touched.files.contains(path) }))
        .collect();
    given["nodes"] = (measured.nodes.iter())
        .map(|node| {
            json!({
                "key": node.key.to_string(),
                "kind": node.kind,
                "name": node.name,
                "change": node.touch.as_str(),
                "touches": touched.nodes.contains(&node.key),
            })
        })
        .collect();
    if let Some(why) = &measured.uncompared {
        given["uncompared"] = json!(why);
    }
    given["touches"] = json!(touched.any());
    given
}

/// The files the branch's own commits since `merge_base` change; none where git cannot say.
fn own_files(branch: &Branch, merge_base: &str) -> BTreeSet<String> {
    let commits = branch.git.commits(branch.tree(), Some(merge_base));
    (commits.ok().flatten().into_iter().flatten())
        .flat_map(|commit| commit.files)
        .map(|file| file.path)
        .collect()
}

/// The nodes of `nodes` that stand at the commit `tip`, which the repository under `branch`'s tree
/// holds, as the approved spec diff of the Assembly whose Yard Log on its branch `split` is has
/// them: those of that spec diff whose own content is the same at `tip` and at the commit of that
/// branch that holds the spec diff's state root ([`pinned`]). None where no commit of that branch
/// holds it, or either commit's `spec/` does not read.
fn as_approved(
    (branch, (split_on, split)): (&Branch, (&Branch, &YardLog)),
    nodes: &[MovedNode],
    tip: &str,
) -> BTreeSet<Key> {
    let Some(pin) = gates::latest_pin(split) else {
        return BTreeSet::new();
    };
    let approved: BTreeSet<Key> = render_spec_diff::approved_nodes(split)
        .into_iter()
        .collect();
    let candidates: BTreeSet<Key> = (nodes.iter())
        .map(|node| node.key)
        .filter(|key| approved.contains(key))
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    let Some(held) = pinned::holding(split_on, &split.root.base, &pin.state_root) else {
        return BTreeSet::new();
    };
    match part::changed_between(branch.tree(), (&held, Some(tip)), &candidates) {
        Ok(differing) => candidates.difference(&differing).copied().collect(),
        Err(_) => BTreeSet::new(),
    }
}

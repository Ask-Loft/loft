//! Where an Assembly's branch stands against its base, as `loft yard read` gives it (the Feature
//! "Follow the base"): the base as git last fetched it, from the remote-tracking branch the local
//! base branch tracks, else the local base branch, with its tip and the branch's merge base with
//! it; the move, the commits from that merge base to the tip; and what the move touches, each file
//! it changes and each spec node it changes, by comparing `spec/` at the merge base and at the
//! tip, each marked where it touches the Assembly. Nothing is fetched, and where git fails or the
//! base shares no history with the branch, the read gives no such position. A move of the base is
//! measured so for the holds a write, an answer and a pull request's record are held to too
//! ([`super::base_facts`]).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::standing::behind::{HeldTo, MovedNode, Touches, touches};
use yardlog::record::assembly::Commit;
use yardlog::record::body::{Touched, TouchedNode};
use yardlog::{Key, YardLog};
use yardlog_store::base::Behind;

use crate::yard::branch::Branch;
use crate::yard::page::render_spec_diff;
use crate::yard::page::views::{moved, part};

/// What a move of an Assembly's base is measured against: the branch, the Assembly's Yard Log, its
/// main's where it is a sub-assembly, and the Yard Log whose approved spec diff gives the split,
/// its main's or its own.
pub struct Against<'a> {
    branch: &'a Branch,
    log: &'a YardLog,
    split: Option<&'a YardLog>,
    main: Option<&'a YardLog>,
}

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

/// The main Assembly's Yard Log of the sub-assembly whose Yard Log is `log`, as `branch` finds it,
/// or why it found none; none where `log` is no sub-assembly's.
pub fn main_of(branch: &Branch, log: &YardLog) -> Option<Result<YardLog, String>> {
    log.is_sub_assembly().then(|| branch.main_of(log))
}

/// Whether the Assembly whose Yard Log is `log` is a main whose approved spec diff gives its
/// sub-assemblies their parts.
fn is_main(log: &YardLog) -> bool {
    yardlog::assembly::parts::approved(log, &BTreeSet::new()).is_some()
}

impl<'a> Against<'a> {
    /// What a move of the base of the Assembly whose Yard Log is `log`, on `branch`, is measured
    /// against, with `main`, its main's Yard Log as [`main_of`] found it.
    pub fn new(
        branch: &'a Branch,
        log: &'a YardLog,
        main: Option<&'a Result<YardLog, String>>,
    ) -> Self {
        let found = main.and_then(|found| found.as_ref().ok());
        let split = match main {
            Some(_) => found,
            None => is_main(log).then_some(log),
        };
        Self {
            branch,
            log,
            split,
            main: found,
        }
    }

    /// What the Assembly holds to against a move of its base: the files the branch's own commits
    /// since `merge_base` change, the nodes its spec diff adds, changes or removes, and those its
    /// answer to the intent names.
    pub fn held_to(&self, merge_base: &str) -> HeldTo {
        HeldTo {
            files: own_files(self.branch, merge_base),
            diff: spec_diff(self.log),
            named: self.named(),
            as_approved: BTreeSet::new(),
        }
    }

    /// What the Assembly holds to against a rebase: the nodes its approved spec diff adds, changes
    /// or removes, none before one is approved, and those its answer to the intent names; no file.
    pub fn approved_to(&self) -> HeldTo {
        let approved: BTreeSet<Key> = (render_spec_diff::approved_nodes(self.log).iter())
            .filter_map(|key| Key::parse(key).ok())
            .collect();
        let pinned = self.log.assembly().is_some_and(|a| !a.pins.is_empty());
        HeldTo {
            files: BTreeSet::new(),
            diff: pinned.then_some(approved),
            named: self.named(),
            as_approved: BTreeSet::new(),
        }
    }

    /// The nodes the Assembly's answer to the intent names: its share of its main's, for a
    /// sub-assembly.
    fn named(&self) -> BTreeSet<Key> {
        match self.main {
            Some(main) => yardlog::assembly::parts::named_for(main, self.log),
            None => render_spec_diff::answer_names(self.log),
        }
    }

    /// The move of the base from the commit `from` to the commit `to`, whose commits are
    /// `commits`, measured against what the Assembly holds to, `held`: a node that stands at `to`
    /// as the approved spec diff of the split has it touches nothing.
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
        let held = HeldTo {
            as_approved: self.split.map_or_else(BTreeSet::new, |split| {
                as_approved(self.branch, split, &nodes, to)
            }),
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
}

/// Where the branch of the Assembly `against` measures stands against its base, as the branch's
/// git last fetched it, `fork`.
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

/// The nodes the spec diff of `log` adds, changes or removes; none before it has one.
fn spec_diff(log: &YardLog) -> Option<BTreeSet<Key>> {
    let lists = render_spec_diff::nodes(log)?;
    let keys = ["added", "changed", "removed"]
        .into_iter()
        .flat_map(|list| lists[list].as_array().cloned().unwrap_or_default())
        .filter_map(|entry| entry["key"].as_str().and_then(|key| Key::parse(key).ok()));
    Some(keys.collect())
}

/// The nodes of `nodes` that stand at the commit `tip` as the approved spec diff of the main
/// Assembly whose Yard Log is `main` has them: those of that spec diff whose own content is the
/// same at `tip` and at the commit the spec diff was pinned at. None where it was pinned at no
/// commit, or either commit's `spec/` does not read.
fn as_approved(branch: &Branch, main: &YardLog, nodes: &[MovedNode], tip: &str) -> BTreeSet<Key> {
    let pinned = (main.assembly().and_then(|assembly| assembly.pins.last()))
        .and_then(|pin| pin.commit.as_deref());
    let Some(pinned) = pinned else {
        return BTreeSet::new();
    };
    let approved: BTreeSet<String> = render_spec_diff::approved_nodes(main).into_iter().collect();
    let candidates: BTreeSet<Key> = (nodes.iter())
        .map(|node| node.key)
        .filter(|key| approved.contains(&key.to_string()))
        .collect();
    if candidates.is_empty() {
        return candidates;
    }
    match part::changed_between(branch.tree(), (pinned, tip), &candidates) {
        Ok(differing) => candidates.difference(&differing).copied().collect(),
        Err(_) => BTreeSet::new(),
    }
}

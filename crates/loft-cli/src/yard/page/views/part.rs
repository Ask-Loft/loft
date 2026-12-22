//! A sub-assembly's tree compared with its part of the main Assembly's approved spec diff (the
//! Feature "Accept a sub-assembly's part in its main"), over three documents: the tree, the main's
//! `spec/` at the commit its approved spec diff was pinned at, and the base revision the
//! sub-assembly's `spec-change` view compares with. Each node and decision of the part stands in
//! the tree as it stands at that commit, present or removed, and every other one as the base holds
//! it. Nodes are compared by what each says itself, its children left out, as `loft status`
//! compares them, so a Feature Group's list of its Features and a Product's list of its Feature
//! Groups count only through those Features and Feature Groups, each held to the part or to the
//! base; and a node of the part that the base already holds as that commit has it stands as both
//! have it, with nothing left to compare.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use loftspec::codec;
use loftspec::compare::diff::{content_changes, decision_changes};
use loftspec::identity::Key;
use loftspec::ids::{DecisionId, NodeId};
use loftspec::model::document::Document;
use loftspec_store::repository::GitCommand;

use crate::stop::Stop;
use crate::tree::{base, opened};

/// How a node or decision of the tree differs from what the sub-assembly's part asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The part adds or changes it, and the tree lacks it.
    Lacking,
    /// The part removes it, and the tree holds it.
    Unremoved,
    /// The tree holds it otherwise than the part has it.
    Otherwise,
    /// It is not in the part, and the tree holds it otherwise than the base.
    Outside,
}

impl How {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lacking => "lacking",
            Self::Unremoved => "unremoved",
            Self::Otherwise => "otherwise",
            Self::Outside => "outside",
        }
    }
}

/// A node or decision of the tree that differs, by its key, its kind and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Differing {
    pub key: Key,
    pub kind: &'static str,
    pub name: String,
    pub how: How,
}

/// Each node and decision of the specification under `tree` that differs from what the part
/// whose keys are `part` asks: the part as the main's `spec/` holds it at `commit`, and the rest
/// as the revision `base` holds it; those of the part first.
///
/// # Errors
///
/// The tree, the base or the main's `spec/` at `commit` does not read; the message says which.
pub fn differing(
    tree: &Path,
    (base, commit): (&str, &str),
    part: &BTreeSet<Key>,
) -> Result<Vec<Differing>, String> {
    let said = |stop: Stop| stop.lines.join("; ");
    let (_, held) = opened::document(tree).map_err(said)?;
    let git = GitCommand::default();
    let based = base::read_tree(&git, tree, base).map_err(said)?;
    let pinned = main_at(&git, tree, commit)?;
    Ok(compared(part, (&held, &pinned, &based.document)))
}

/// Each node and decision of those whose keys are `keys` whose own content differs between the
/// main's `spec/` at the commit `then` and at the commit `now`, under `tree`: the revised spec diff
/// of a main Assembly against the one approved before it (the Feature "Accept a sub-assembly's
/// part in its main"), compared as [`differing`] compares them.
///
/// # Errors
///
/// The main's `spec/` at either commit does not read; the message says which.
pub fn changed_between(
    tree: &Path,
    (then, now): (&str, &str),
    keys: &BTreeSet<Key>,
) -> Result<BTreeSet<Key>, String> {
    let git = GitCommand::default();
    let (then, now) = (main_at(&git, tree, then)?, main_at(&git, tree, now)?);
    Ok((changes(&then, &now).into_iter())
        .map(|(key, _)| key)
        .filter(|key| keys.contains(key))
        .collect())
}

/// The main's `spec/` at `commit`, read through `git` under `tree`.
fn main_at(git: &GitCommand, tree: &Path, commit: &str) -> Result<Document, String> {
    let files = git.spec_files_at(tree, commit).map_err(|error| {
        format!("the main's `spec/` at the commit {commit} cannot be read: {error}")
    })?;
    codec::read(&files).map_err(|errors| base::unread(commit, &errors).lines.join("; "))
}

/// Each node and decision of `held` that differs from the part whose keys are `part`, as `pinned`
/// holds it, or else from `based`.
fn compared(
    part: &BTreeSet<Key>,
    (held, pinned, based): (&Document, &Document, &Document),
) -> Vec<Differing> {
    let names = [held, pinned, based].map(Names::of);
    let name = |key: Key, first: usize| {
        let mut sides = [first, 0, 1, 2].into_iter();
        sides
            .find_map(|side| names[side].0.get(&key))
            .cloned()
            .unwrap_or(("node", String::new()))
    };
    let mut differs = Vec::new();
    for (key, change) in changes(pinned, held) {
        if !part.contains(&key) {
            continue;
        }
        let (how, from) = match change {
            Change::Added => (How::Unremoved, 0),
            Change::Changed => (How::Otherwise, 0),
            Change::Removed => (How::Lacking, 1),
        };
        let (kind, name) = name(key, from);
        differs.push(Differing {
            key,
            kind,
            name,
            how,
        });
    }
    for (key, change) in changes(based, held) {
        if part.contains(&key) {
            continue;
        }
        let from = if change == Change::Removed { 2 } else { 0 };
        let (kind, name) = name(key, from);
        differs.push(Differing {
            key,
            kind,
            name,
            how: How::Outside,
        });
    }
    differs
}

/// What one document does to a node or decision of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    Added,
    Changed,
    Removed,
}

/// Each node and decision `now` adds, changes or removes against `then`, by its key: the nodes,
/// then the decisions, each added, changed and removed in turn.
pub(super) fn changes(then: &Document, now: &Document) -> Vec<(Key, Change)> {
    let nodes = content_changes(then, now);
    let decisions = decision_changes(then, now);
    let of_nodes = |ids: &[NodeId]| ids.iter().map(|id| id.key()).collect::<Vec<_>>();
    let of_decisions = |ids: &[DecisionId]| ids.iter().map(|id| id.key()).collect::<Vec<_>>();
    [
        (Change::Added, of_nodes(&nodes.added)),
        (Change::Changed, of_nodes(&nodes.changed)),
        (Change::Removed, of_nodes(&nodes.removed)),
        (Change::Added, of_decisions(&decisions.added)),
        (Change::Changed, of_decisions(&decisions.changed)),
        (Change::Removed, of_decisions(&decisions.removed)),
    ]
    .into_iter()
    .flat_map(|(change, keys)| keys.into_iter().map(move |key| (key, change)))
    .collect()
}

/// The kind and name of each keyed node and decision of a document, by its key; a decision by its
/// title.
struct Names(BTreeMap<Key, (&'static str, String)>);

impl Names {
    fn of(document: &Document) -> Self {
        let mut names = BTreeMap::new();
        document.walk(&mut |node| {
            if let Some(id) = node.id() {
                names.insert(id.key(), (node.kind().as_str(), node.name().into_owned()));
            }
        });
        for decision in &document.decisions {
            names.insert(decision.id.key(), ("decision", decision.title.clone()));
        }
        Self(names)
    }
}

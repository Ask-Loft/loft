//! A sub-assembly's tree compared with its part of the main Assembly's approved spec diff (the
//! Feature "Accept a sub-assembly's part in its main"), over three documents: the tree, the main's
//! `spec/` at the commit of its branch that holds its approved spec diff's state root, and the base
//! revision the sub-assembly's `spec-change` view compares with. Each node and decision of the
//! part stands in the tree as it stands at that commit, present or removed, and every other one as
//! the base holds it. Nodes are compared by what each says itself, its children left out, as
//! `loft status`
//! compares them, so a Feature Group's list of its Features and a Product's list of its Feature
//! Groups count only through those Features and Feature Groups, each held to the part or to the
//! base; and a node of the part that the base already holds as that commit has it stands as both
//! have it, with nothing left to compare.

use std::collections::BTreeSet;
use std::path::Path;

use loftspec::identity::Key;
use loftspec::model::document::Document;
use loftspec_store::repository::GitCommand;
use yardlog::assembly::answered::Touch;

use super::{Placed, changes};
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

/// The main's `spec/` at `commit`, read through `git` under `tree`.
fn main_at(git: &GitCommand, tree: &Path, commit: &str) -> Result<Document, String> {
    base::document_at(git, tree, commit, "the main's `spec/`")
}

/// Each node and decision of those whose keys are `keys` whose own content differs between the
/// main's `spec/` at the commit `then` and at the commit `now`, under `tree`, or as the tree holds
/// it where `now` is none: the revised spec diff of a main Assembly against the one approved before
/// it (the Feature "Accept a sub-assembly's part in its main"), compared as [`differing`] compares
/// them.
///
/// # Errors
///
/// The main's `spec/` at either commit, or in the tree, does not read; the message says which.
pub fn changed_between(
    tree: &Path,
    (then, now): (&str, Option<&str>),
    keys: &BTreeSet<Key>,
) -> Result<BTreeSet<Key>, String> {
    let git = GitCommand::default();
    let then = main_at(&git, tree, then)?;
    let now = match now {
        Some(now) => main_at(&git, tree, now)?,
        None => {
            opened::document(tree)
                .map_err(|stop| stop.lines.join("; "))?
                .1
        }
    };
    Ok((changes(&then, &now).into_iter())
        .map(|(key, _)| key)
        .filter(|key| keys.contains(key))
        .collect())
}

/// Each node and decision of `held` that differs from the part whose keys are `part`, as `pinned`
/// holds it, or else from `based`.
fn compared(
    part: &BTreeSet<Key>,
    (held, pinned, based): (&Document, &Document, &Document),
) -> Vec<Differing> {
    let placed = [held, pinned, based].map(Placed::of);
    let name = |key: Key, first: usize| {
        let mut sides = [first, 0, 1, 2].into_iter();
        sides
            .find_map(|side| placed[side].get(key))
            .map_or(("node", String::new()), |found| {
                (found.kind, found.name.clone())
            })
    };
    let mut differs = Vec::new();
    for (key, touch) in changes(pinned, held) {
        if !part.contains(&key) {
            continue;
        }
        let (how, from) = match touch {
            Touch::Added => (How::Unremoved, 0),
            Touch::Changed => (How::Otherwise, 0),
            Touch::Removed => (How::Lacking, 1),
        };
        let (kind, name) = name(key, from);
        differs.push(Differing {
            key,
            kind,
            name,
            how,
        });
    }
    for (key, touch) in changes(based, held) {
        if part.contains(&key) {
            continue;
        }
        let from = if touch == Touch::Removed { 2 } else { 0 };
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

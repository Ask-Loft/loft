//! The spec nodes a move of an Assembly's base changes (the Feature "Follow the base"): `spec/` at
//! the branch's merge base with its base compared with `spec/` at the base's tip, as git holds
//! them, node by node and decision by decision, by what each says itself, its children left out,
//! as `loft status` compares them. A commit that holds no `spec/` holds an empty document. Each
//! comes with its kind, its name and the nodes above it, as the tip holds it, or as the merge base
//! held it where the move removes it.

use std::path::Path;

use loftspec::codec;
use loftspec::model::document::Document;
use loftspec_store::repository::GitCommand;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::standing::behind::MovedNode;

use super::{Placed, changes};
use crate::tree::base;

/// Why `spec/` at the two ends of a move was not compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncompared {
    /// git cannot give the files of `spec/` at one end: git's reason.
    Git(String),
    /// `spec/` at one end does not read, as in a Format this `loft` does not read: what does not.
    Unread(String),
}

impl Uncompared {
    /// Why, in words.
    pub fn message(&self) -> &str {
        match self {
            Self::Git(why) | Self::Unread(why) => why,
        }
    }
}

/// Each node and decision that the specification at the commit `to` adds, changes or removes
/// against the one at the commit `from`, under `tree`: the nodes, then the decisions.
///
/// # Errors
///
/// git cannot give `spec/` at either commit, or it does not read there; the message says which.
pub fn moved(tree: &Path, (from, to): (&str, &str)) -> Result<Vec<MovedNode>, Uncompared> {
    let git = GitCommand::default();
    let (then, now) = (spec_at(&git, tree, from)?, spec_at(&git, tree, to)?);
    let (then, now) = match (then, now) {
        (Some(then), Some(now)) => (then, now),
        (Some(then), None) => {
            let now = Document::empty(then.id);
            (then, now)
        }
        (None, Some(now)) => (Document::empty(now.id), now),
        (None, None) => return Ok(Vec::new()),
    };
    let (was, is) = (Placed::of(&then), Placed::of(&now));
    let nodes = changes(&then, &now).into_iter().map(|(key, touch)| {
        let placed = if touch == Touch::Removed { &was } else { &is };
        let (kind, name) = placed.get(key).map_or(("node", String::new()), |found| {
            (found.kind, found.name.clone())
        });
        MovedNode {
            key,
            kind: kind.to_owned(),
            name,
            touch,
            above: placed.above(key),
        }
    });
    Ok(nodes.collect())
}

/// The document `spec/` holds at `commit`, read through `git` under `tree`; none where the commit
/// holds no `spec/`.
fn spec_at(git: &GitCommand, tree: &Path, commit: &str) -> Result<Option<Document>, Uncompared> {
    let files = (git.spec_files_at(tree, commit)).map_err(|error| {
        Uncompared::Git(format!(
            "`spec/` at the commit {commit} cannot be read: {error}"
        ))
    })?;
    if files.is_empty() {
        return Ok(None);
    }
    let read = codec::read(&files);
    read.map(Some)
        .map_err(|errors| Uncompared::Unread(base::unread(commit, &errors).lines.join("; ")))
}

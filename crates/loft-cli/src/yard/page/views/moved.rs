//! The spec nodes a move of an Assembly's base changes (the Feature "Follow the base"): `spec/` at
//! the branch's merge base with its base compared with `spec/` at the base's tip, as git holds
//! them, node by node and decision by decision, by what each says itself, its children left out,
//! as `loft status` compares them. Each comes with its kind, its name and the nodes above it, as
//! the tip holds it, or as the merge base held it where the move removes it.

use std::collections::BTreeMap;
use std::path::Path;

use loftspec::codec;
use loftspec::identity::Key;
use loftspec::ids::NodeId;
use loftspec::model::document::Document;
use loftspec::model::node::Node;
use loftspec_store::repository::GitCommand;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::standing::behind::MovedNode;

use super::part::{Change, changes};
use crate::tree::base;

/// Each node and decision that the specification at the commit `to` adds, changes or removes
/// against the one at the commit `from`, under `tree`: the nodes, then the decisions.
///
/// # Errors
///
/// `spec/` at either commit does not read; the message says which.
pub fn moved(tree: &Path, (from, to): (&str, &str)) -> Result<Vec<MovedNode>, String> {
    let git = GitCommand::default();
    let (then, now) = (spec_at(&git, tree, from)?, spec_at(&git, tree, to)?);
    let (was, is) = (Placed::of(&then), Placed::of(&now));
    let nodes = changes(&then, &now).into_iter().map(|(key, change)| {
        let (touch, placed) = match change {
            Change::Added => (Touch::Added, &is),
            Change::Changed => (Touch::Changed, &is),
            Change::Removed => (Touch::Removed, &was),
        };
        let (kind, name) = placed.0.get(&key).map_or(("node", String::new()), |found| {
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

/// `spec/` at `commit`, read through `git` under `tree`.
fn spec_at(git: &GitCommand, tree: &Path, commit: &str) -> Result<Document, String> {
    let files = git
        .spec_files_at(tree, commit)
        .map_err(|error| format!("`spec/` at the commit {commit} cannot be read: {error}"))?;
    codec::read(&files).map_err(|errors| base::unread(commit, &errors).lines.join("; "))
}

/// A keyed node or decision of a document: its kind, its name, and the key of the node above it.
struct Place {
    kind: &'static str,
    name: String,
    parent: Option<Key>,
}

/// Each keyed node and decision of a document, by its key; a decision by its title, with nothing
/// above it.
struct Placed(BTreeMap<Key, Place>);

impl Placed {
    fn of(document: &Document) -> Self {
        let mut placed = Self(BTreeMap::new());
        for root in document.root_nodes() {
            placed.visit(root, None);
        }
        for decision in &document.decisions {
            let place = Place {
                kind: "decision",
                name: decision.title.clone(),
                parent: None,
            };
            placed.0.insert(decision.id.key(), place);
        }
        placed
    }

    fn visit(&mut self, node: Node<'_>, parent: Option<Key>) {
        let key = node.id().map(NodeId::key);
        if let Some(key) = key {
            let place = Place {
                kind: node.kind().as_str(),
                name: node.name().into_owned(),
                parent,
            };
            self.0.insert(key, place);
        }
        for child in node.children() {
            self.visit(child, key.or(parent));
        }
    }

    /// The key of each node above the node of `key`, the nearest first.
    fn above(&self, key: Key) -> Vec<Key> {
        let mut above = Vec::new();
        let mut at = self.0.get(&key).and_then(|place| place.parent);
        while let Some(parent) = at {
            if above.contains(&parent) {
                break;
            }
            above.push(parent);
            at = self.0.get(&parent).and_then(|place| place.parent);
        }
        above
    }
}

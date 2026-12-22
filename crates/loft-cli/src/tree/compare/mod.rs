//! Specifications compared node by node and decision by decision, by what each says itself, its
//! children left out, as `loft status` compares them: what one document does to each node and
//! decision of another, and each keyed node and decision of a document by its key, with its kind,
//! its name and the node above it, by which a comparison names what it finds. A sub-assembly's
//! tree is compared so with its part of its main's spec diff ([`part`]), and a move of an
//! Assembly's base by `spec/` at its two ends ([`moved`]).

pub mod moved;
pub mod part;

use std::collections::BTreeMap;

use loftspec::compare::diff::{content_changes, decision_changes};
use loftspec::identity::Key;
use loftspec::ids::{DecisionId, NodeId};
use loftspec::model::document::Document;
use loftspec::model::node::Node;
use yardlog::assembly::answered::Touch;

/// Each node and decision `now` adds, changes or removes against `then`, by its key: the nodes,
/// then the decisions, each added, changed and removed in turn.
pub fn changes(then: &Document, now: &Document) -> Vec<(Key, Touch)> {
    let nodes = content_changes(then, now);
    let decisions = decision_changes(then, now);
    let of_nodes = |ids: &[NodeId]| ids.iter().map(|id| id.key()).collect::<Vec<_>>();
    let of_decisions = |ids: &[DecisionId]| ids.iter().map(|id| id.key()).collect::<Vec<_>>();
    [
        (Touch::Added, of_nodes(&nodes.added)),
        (Touch::Changed, of_nodes(&nodes.changed)),
        (Touch::Removed, of_nodes(&nodes.removed)),
        (Touch::Added, of_decisions(&decisions.added)),
        (Touch::Changed, of_decisions(&decisions.changed)),
        (Touch::Removed, of_decisions(&decisions.removed)),
    ]
    .into_iter()
    .flat_map(|(touch, keys)| keys.into_iter().map(move |key| (key, touch)))
    .collect()
}

/// A keyed node or decision of a document: its kind, its name, and the key of the keyed node
/// above it.
pub struct Place {
    pub kind: &'static str,
    pub name: String,
    pub parent: Option<Key>,
}

/// Each keyed node and decision of a document, by its key; a decision by its title, with nothing
/// above it.
pub struct Placed(BTreeMap<Key, Place>);

impl Placed {
    pub fn of(document: &Document) -> Self {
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

    /// The node or decision whose key is `key`, where the document holds it.
    pub fn get(&self, key: Key) -> Option<&Place> {
        self.0.get(&key)
    }

    /// The key of each node above the node of `key`, the nearest first; a key carried twice, which
    /// could lead back to a node passed already, ends the walk there.
    pub fn above(&self, key: Key) -> Vec<Key> {
        let mut above = Vec::new();
        let mut at = self.get(key).and_then(|place| place.parent);
        while let Some(parent) = at {
            if above.contains(&parent) {
                break;
            }
            above.push(parent);
            at = self.get(parent).and_then(|place| place.parent);
        }
        above
    }
}

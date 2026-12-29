//! The document a sub-assembly's tree holds once it takes its part of the main Assembly's approved
//! spec diff (the Feature "Write a sub-assembly's part onto its tree"): the base, with each node and
//! decision of the part as the main's `spec/` at the pinned commit has it. A node of the part that
//! `spec/` holds there comes alone, its own content without the nodes beneath it, under the parent
//! it has there, right after the nearest of its siblings there that the document holds; a node the
//! document holds already keeps the nodes beneath it. One `spec/` no longer holds there is removed.
//! Each node and decision of the part writes the edges it writes there and carries the label
//! binding it has there, and an edge whose end the document no longer holds is dropped. The
//! registries gain each tag and category a node applies that `spec/` defines there and they lack.
//! Every other node stays as the base holds it.

use std::collections::BTreeSet;

use loftspec::change::edit::{self, Found, OwnedNode, Parent, Subtree};
use loftspec::identity::Key;
use loftspec::ids::{ComponentId, NodeId};
use loftspec::kind::NodeKind;
use loftspec::model::decision::Decision;
use loftspec::model::document::Document;
use loftspec::model::edge::{Edge, EdgeTarget};
use loftspec::model::index::carried_keys;
use loftspec::model::node::Node;
use loftspec::model::tree::RootComponent;

/// The base `based` with the part whose keys are `part` as `pinned` has it.
///
/// # Errors
///
/// A label of the part that the base cannot take, as [`bindings`] says.
pub(super) fn composed(
    part: &BTreeSet<Key>,
    pinned: &Document,
    based: &Document,
) -> Result<Document, String> {
    let mut document = based.clone();
    for key in part {
        if edit::find(pinned, *key).is_none() {
            removed(&mut document, *key);
        }
    }
    let mut order = Vec::new();
    pinned.walk(&mut |node| order.extend(node.id().filter(|id| part.contains(&id.key()))));
    for id in order {
        brought(&mut document, pinned, id);
    }
    for decision in (pinned.decisions.iter()).filter(|decision| part.contains(&decision.id.key())) {
        decided(&mut document, decision.clone());
    }
    edges(&mut document, pinned, part);
    bindings(&mut document, pinned, part)?;
    tags(&mut document, pinned);
    categories(&mut document, pinned);
    Ok(document)
}

/// Gives each node and decision of the part the binding of its label `pinned` holds, or none
/// where it holds none: a node the part removes keeps its label departed, as a format of the
/// main's `spec/` left it. Every binding of the part goes before any is given, so that two nodes
/// of the part that trade labels do not clash.
///
/// # Errors
///
/// A live label `pinned` gives a node of the part that `document` gives another node, or a binding
/// `document` refuses; the message names the node, the label and the other node.
fn bindings(
    document: &mut Document,
    pinned: &Document,
    part: &BTreeSet<Key>,
) -> Result<(), String> {
    for key in part {
        if let Some(element) = document.bindings.get(*key).map(|binding| binding.element) {
            document.bindings.unbind(element);
        }
    }
    for key in part {
        let Some(binding) = pinned.bindings.get(*key) else {
            continue;
        };
        let label = binding.label;
        let holder = (document.bindings.live())
            .find(|held| !binding.departed && held.label == label)
            .map(|held| held.element.key());
        if let Some(holder) = holder {
            return Err(format!(
                "the main's `spec/` gives {key} the label {label}, which the base gives {holder}"
            ));
        }
        (document.bindings.record(binding.clone()))
            .map_err(|refused| format!("the label {label} of {key} is refused: {refused}"))?;
    }
    Ok(())
}

/// Removes the node or decision `key` finds from `document`, with every node beneath it.
fn removed(document: &mut Document, key: Key) {
    let node = match edit::find(document, key) {
        Some(Found::Node(node)) => node.id(),
        Some(Found::Decision(_)) => {
            document
                .decisions
                .retain(|decision| decision.id.key() != key);
            return;
        }
        None => return,
    };
    if let Some(node) = node {
        let _ = edit::detach(document, node);
    }
}

/// Brings the node `id` into `document` as `pinned` holds it, alone, at its place there: a node
/// `document` holds takes its own content and moves there, keeping the nodes beneath it, and one
/// it does not hold is put there. One `document` holds in another kind under the same key, as a
/// Constraint that `pinned` holds as a Quality Attribute, is taken out with every node beneath it
/// and the node of the new kind put there. A node whose parent `document` does not hold stays out,
/// for the caller's comparison to name.
fn brought(document: &mut Document, pinned: &Document, id: NodeId) {
    let Some(Found::Node(node)) = edit::find(pinned, id.key()) else {
        return;
    };
    let alone = owned(pinned, node).alone();
    let Some((parent, siblings)) = edit::siblings(pinned, id) else {
        return;
    };
    let parent = match (parent, &alone) {
        (Parent::Root(_), OwnedNode::RootComponent(root)) => Parent::Root(Some(root.slug.clone())),
        (parent, _) => parent,
    };
    let old = match edit::find(document, id.key()) {
        Some(Found::Node(node)) => node.id(),
        _ => None,
    };
    if let Some(old) = old.filter(|old| *old != id) {
        let _ = edit::detach(document, old);
    }
    let held = old == Some(id);
    if held && edit::replace(document, alone.clone()).is_err() {
        return;
    }
    let position = position(document, &parent, id, &siblings);
    if !held {
        let _ = edit::insert(document, parent, position, Subtree::new(alone));
        return;
    }
    let placed = edit::siblings(document, id).and_then(|(now, keys)| {
        let at = keys.iter().position(|key| *key == Some(id.key()))?;
        Some(same(&now, &parent) && at == position)
    });
    if placed == Some(false) {
        let _ = edit::move_node(document, id, parent, position);
    }
}

/// `node` of `document`, owned: a root Component with its slug.
fn owned(document: &Document, node: Node<'_>) -> OwnedNode {
    let key = node.id().map(NodeId::key);
    let root = (document.components.iter())
        .find(|root| root.component.id.map(ComponentId::key) == key && key.is_some());
    match root {
        Some(root) => OwnedNode::RootComponent(RootComponent::clone(root)),
        None => OwnedNode::from(node),
    }
}

/// Whether two parents are the same: the root, whatever slug each gives, or the same node.
fn same(one: &Parent, other: &Parent) -> bool {
    match (one, other) {
        (Parent::Root(_), Parent::Root(_)) => true,
        (Parent::Node(one), Parent::Node(other)) => one == other,
        _ => false,
    }
}

/// The position for `id` in `parent`'s list of its kind in `document`, that list without it:
/// right after the nearest of `siblings` before it that the list holds, else first.
fn position(document: &Document, parent: &Parent, id: NodeId, siblings: &[Option<Key>]) -> usize {
    let own = Some(id.key());
    let listed: Vec<Option<Key>> = (listed(document, parent, id.kind()).into_iter())
        .filter(|key| *key != own)
        .collect();
    let before: Vec<&Option<Key>> = siblings.iter().take_while(|key| **key != own).collect();
    (before.into_iter().rev())
        .find_map(|sibling| {
            listed
                .iter()
                .position(|key| key == sibling && key.is_some())
        })
        .map_or(0, |at| at + 1)
}

/// The keys of the nodes of `kind` in `parent`'s list in `document`, in order; none where the
/// document does not hold `parent`.
fn listed(document: &Document, parent: &Parent, kind: NodeKind) -> Vec<Option<Key>> {
    let nodes: Vec<Node<'_>> = match parent {
        Parent::Root(_) => document.root_nodes().collect(),
        Parent::Node(id) => match edit::find(document, id.key()) {
            Some(Found::Node(node)) => node.children(),
            _ => Vec::new(),
        },
    };
    (nodes.into_iter().filter(|node| node.kind() == kind))
        .map(|node| node.id().map(NodeId::key))
        .collect()
}

/// Gives `document` the decision `decision`, in place of the one of its key, or after the others.
fn decided(document: &mut Document, decision: Decision) {
    match (document.decisions.iter_mut()).find(|held| held.id == decision.id) {
        Some(held) => *held = decision,
        None => document.decisions.push(decision),
    }
}

/// Gives each node and decision of the part the edges it writes in `pinned`, and drops each edge
/// whose source or target `document` does not hold.
fn edges(document: &mut Document, pinned: &Document, part: &BTreeSet<Key>) {
    let sourced = |edge: &Edge| part.contains(&edge.source().key());
    document.edges.retain(|edge| !sourced(edge));
    (document.edges).extend(pinned.edges.iter().copied().filter(|edge| sourced(edge)));
    let carried = carried_keys(document);
    document.edges.retain(|edge| {
        carried.contains(&edge.source().key())
            && match edge.target() {
                EdgeTarget::Element(target) => carried.contains(&target.key()),
                EdgeTarget::Former(_) => true,
            }
    });
}

/// Adds to the document's registry each tag one of its nodes applies that `pinned` defines and it
/// does not.
fn tags(document: &mut Document, pinned: &Document) {
    let mut applied = BTreeSet::new();
    document.walk(&mut |node| {
        let tags = node.details().map_or(&[][..], |details| &details.tags[..]);
        applied.extend(tags.iter().cloned());
    });
    let defined: BTreeSet<_> = document.tags.iter().map(|tag| tag.name.clone()).collect();
    let missing = (pinned.tags.iter())
        .filter(|tag| applied.contains(&tag.name) && !defined.contains(&tag.name))
        .cloned()
        .collect::<Vec<_>>();
    document.tags.extend(missing);
}

/// Adds to the document's registry each category one of its Constraints is bound to that `pinned`
/// defines and it does not.
fn categories(document: &mut Document, pinned: &Document) {
    let mut bound = BTreeSet::new();
    document.walk(&mut |node| {
        if let Node::Constraint(constraint) = node
            && let Some(binding) = &constraint.binding
        {
            bound.insert(binding.category.clone());
        }
    });
    let defined: BTreeSet<_> = (document.categories.iter())
        .map(|category| category.name.clone())
        .collect();
    let missing = (pinned.categories.iter())
        .filter(|category| bound.contains(&category.name) && !defined.contains(&category.name))
        .cloned()
        .collect::<Vec<_>>();
    document.categories.extend(missing);
}

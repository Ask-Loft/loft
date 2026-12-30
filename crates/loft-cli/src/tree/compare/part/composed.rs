//! The document a sub-assembly's tree holds once it takes its part of the main Assembly's approved
//! spec diff (the Feature "Write a sub-assembly's part onto its tree"): the base, with each node and
//! decision of the part as the main's `spec/` at the pinned commit has it. A node of the part that
//! `spec/` holds there comes alone, its own content without the nodes beneath it, under the parent
//! it has there, right after the nearest of its siblings there that the document holds; a node the
//! document holds already keeps the nodes beneath it. One `spec/` no longer holds there is removed,
//! once the part's nodes are brought, with the nodes beneath it but those `spec/` moved out of it.
//! Each node and decision of the part writes the edges it writes there and carries the label
//! binding it has there, and an edge whose end the document no longer holds is dropped. The
//! registries gain each tag and category a node applies that `spec/` defines there and they lack.
//! Every other node stays as the base holds it.

use std::collections::{BTreeMap, BTreeSet};

use loftspec::change::edit::{self, Found, OwnedNode, Parent, Subtree};
use loftspec::identity::{Key, Label};
use loftspec::ids::{ComponentId, NodeId};
use loftspec::kind::NodeKind;
use loftspec::model::bindings::Binding;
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
    let mut order = Vec::new();
    pinned.walk(&mut |node| order.extend(node.id().filter(|id| part.contains(&id.key()))));
    for id in order {
        brought(&mut document, pinned, id);
    }
    for key in part {
        if edit::find(pinned, *key).is_none() {
            removed(&mut document, pinned, *key);
        }
    }
    for decision in (pinned.decisions.iter()).filter(|decision| part.contains(&decision.id.key())) {
        decided(&mut document, decision.clone());
    }
    edges(&mut document, pinned, part);
    bindings(&mut document, pinned, part)?;
    registries(&mut document, pinned);
    Ok(document)
}

/// Gives each node and decision of the part the binding of its label `pinned` holds: a node the
/// part removes keeps its label departed, as a format of the main's `spec/` left it. Where `pinned`
/// holds none, as where it was pinned before a publish gave the node its label, the node keeps the
/// binding the base gives it ([`kept`]). Every binding of the part goes before any is given, so
/// that two nodes of the part that trade labels do not clash.
///
/// # Errors
///
/// A label of the part that `document` gives another node ([`clash`]), or a binding `document`
/// refuses; the message names the node, the label and the other node, and says whether that one
/// is of the part or of the base.
fn bindings(
    document: &mut Document,
    pinned: &Document,
    part: &BTreeSet<Key>,
) -> Result<(), String> {
    let mut based = BTreeMap::new();
    for key in part {
        if let Some(element) = document.bindings.get(*key).map(|binding| binding.element) {
            based.extend(
                document
                    .bindings
                    .unbind(element)
                    .map(|binding| (*key, binding)),
            );
        }
    }
    for key in part {
        let given = pinned.bindings.get(*key).cloned();
        let Some(binding) = given.or_else(|| based.remove(key).map(|held| kept(document, held)))
        else {
            continue;
        };
        if let Some((label, holder)) = clash(document, &binding) {
            let whose = if part.contains(&holder) {
                "the part also gives"
            } else {
                "the base gives"
            };
            return Err(format!(
                "the part gives {key} the label {label}, which {whose} {holder}"
            ));
        }
        let label = binding.label;
        (document.bindings.record(binding))
            .map_err(|refused| format!("the label {label} of {key} is refused: {refused}"))?;
    }
    Ok(())
}

/// The first label that names `binding`'s node, its label, live or departed, or one of its
/// aliases, and that `document` gives another node or decision so, with that one's key. A
/// withdrawn label names no node, and stays live on the key that a publish settled it on, so it
/// clashes with nothing.
fn clash(document: &Document, binding: &Binding) -> Option<(Label, Key)> {
    let naming = |held: &Binding| {
        let mut labels = vec![held.label];
        labels.extend(&held.aliases);
        labels
    };
    let own = naming(binding);
    let key = binding.element.key();
    (document.bindings.iter())
        .filter(|held| held.element.key() != key)
        .find_map(|held| {
            let label = naming(held).into_iter().find(|label| own.contains(label))?;
            Some((label, held.element.key()))
        })
}

/// The base's binding `binding` of a node of the part to which the main's `spec/` gives no label,
/// as `document` now holds the node: for the node as its kind now is, and departed where
/// `document` no longer holds it.
fn kept(document: &Document, mut binding: Binding) -> Binding {
    match edit::find(document, binding.element.key()) {
        Some(Found::Node(node)) => binding.element = node.id().map_or(binding.element, Into::into),
        Some(Found::Decision(decision)) => binding.element = decision.id.into(),
        None => binding.departed = true,
    }
    binding
}

/// Removes the node or decision `key` finds from `document`, with every node beneath it but each
/// that `pinned` holds, which moves first to its place there with the nodes beneath it: a node the
/// main's `spec/` moved out of the removed one is not removed with it. One whose parent there
/// `document` does not hold goes with it, for the caller's comparison to name.
fn removed(document: &mut Document, pinned: &Document, key: Key) {
    let node = match edit::find(document, key) {
        Some(Found::Node(node)) => node,
        Some(Found::Decision(_)) => {
            document
                .decisions
                .retain(|decision| decision.id.key() != key);
            return;
        }
        None => return,
    };
    let Some(id) = node.id() else {
        return;
    };
    let mut held = Vec::new();
    let mut below = node.children();
    while let Some(child) = below.pop() {
        match child.id() {
            Some(id) if matches!(edit::find(pinned, id.key()), Some(Found::Node(_))) => {
                held.push(id);
            }
            _ => below.extend(child.children()),
        }
    }
    for moved in held {
        if let Some((parent, siblings)) = edit::siblings(pinned, moved) {
            let position = position(document, &parent, moved, &siblings);
            let _ = edit::move_node(document, moved, parent, position);
        }
    }
    let _ = edit::detach(document, id);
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

/// Adds to the document's registries each tag one of its nodes applies, and each category one of
/// its Constraints is bound to, that `pinned` defines and they do not.
fn registries(document: &mut Document, pinned: &Document) {
    let (mut applied, mut bound) = (BTreeSet::new(), BTreeSet::new());
    document.walk(&mut |node| {
        let tags = node.details().map_or(&[][..], |details| &details.tags[..]);
        applied.extend(tags.iter().cloned());
        if let Node::Constraint(constraint) = node
            && let Some(binding) = &constraint.binding
        {
            bound.insert(binding.category.clone());
        }
    });
    gain(&mut document.tags, &pinned.tags, &applied, |tag| &tag.name);
    let categories = &mut document.categories;
    gain(categories, &pinned.categories, &bound, |category| {
        &category.name
    });
}

/// Adds to `registry` each entry of `defined` whose name `used` holds and `registry` lacks.
fn gain<Entry: Clone, Name: Ord>(
    registry: &mut Vec<Entry>,
    defined: &[Entry],
    used: &BTreeSet<Name>,
    name: impl Fn(&Entry) -> &Name,
) {
    let missing: Vec<Entry> = {
        let held: BTreeSet<&Name> = registry.iter().map(&name).collect();
        (defined.iter())
            .filter(|entry| used.contains(name(entry)) && !held.contains(name(entry)))
            .cloned()
            .collect()
    };
    registry.extend(missing);
}

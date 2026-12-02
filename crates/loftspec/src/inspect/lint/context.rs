//! What every rule reads: each keyed node with its parent, in document order, and the edges and
//! registry entries the structural rules count.

use std::collections::{BTreeMap, BTreeSet};

use crate::base::names::TagName;
use crate::ids::{ComponentId, FeatureId, NodeId};
use crate::model::boundary::Boundaries;
use crate::model::document::Document;
use crate::model::edge::Edge;
use crate::model::node::Node;

/// A keyed node and the node that holds it.
#[derive(Clone, Copy)]
pub(super) struct Item<'a> {
    pub node: Node<'a>,
    pub id: NodeId,
    pub parent: Option<NodeId>,
}

impl<'a> Item<'a> {
    /// The node's name; a Requirement's is its statement as rendered.
    pub(super) fn name(&self) -> std::borrow::Cow<'a, str> {
        self.node.name()
    }

    /// The node's body, if it has one.
    pub(super) fn body(&self) -> Option<&'a str> {
        match self.node {
            Node::Section(section) => Some(&section.body),
            node => node.details()?.body.as_deref(),
        }
    }

    /// The tags the node lists.
    pub(super) fn tags(&self) -> impl Iterator<Item = &'a str> {
        self.node
            .details()
            .into_iter()
            .flat_map(|details| details.tags.iter().map(TagName::as_str))
    }
}

pub(super) struct Context<'a> {
    document: &'a Document,
    /// Every keyed node, parents before children, in document order.
    items: Vec<Item<'a>>,
    by_id: BTreeMap<NodeId, usize>,
    realizing: BTreeSet<FeatureId>,
    realized: BTreeSet<ComponentId>,
    /// Which Components are `external`, written or taken on from above (ADR-15).
    boundaries: Boundaries,
}

impl<'a> Context<'a> {
    /// The document the rules read.
    pub(super) const fn document(&self) -> &'a Document {
        self.document
    }

    /// Every keyed node, parents before children, in document order.
    pub(super) fn items(&self) -> impl Iterator<Item = &Item<'a>> {
        self.items.iter()
    }

    /// Whether the Feature realizes a Component.
    pub(super) fn is_realizing(&self, feature: FeatureId) -> bool {
        self.realizing.contains(&feature)
    }

    /// Whether a Feature realizes the Component.
    pub(super) fn is_realized(&self, component: ComponentId) -> bool {
        self.realized.contains(&component)
    }

    /// Whether the Component is `external`, written or taken on from above (ADR-15).
    pub(super) fn is_external(&self, component: ComponentId) -> bool {
        self.boundaries.is_external(component)
    }

    /// Whether the node is an `external` Component, written or taken on from above (ADR-15).
    pub(super) fn is_external_node(&self, node: NodeId) -> bool {
        self.boundaries.is_external_node(node)
    }

    pub(super) fn new(document: &'a Document) -> Self {
        let mut items = Vec::new();
        for root in document.root_nodes() {
            collect(root, None, &mut items);
        }
        let by_id = items
            .iter()
            .enumerate()
            .map(|(index, item)| (item.id, index))
            .collect();
        let mut realizing = BTreeSet::new();
        let mut realized = BTreeSet::new();
        for edge in &document.edges {
            if let Edge::Realizes { feature, component } = *edge {
                realizing.insert(feature);
                realized.insert(component);
            }
        }
        Self {
            document,
            items,
            by_id,
            realizing,
            realized,
            boundaries: Boundaries::of(document),
        }
    }

    pub(super) fn item(&self, id: NodeId) -> Option<&Item<'a>> {
        self.by_id.get(&id).map(|index| &self.items[*index])
    }

    /// The node and every node above it, nearest first.
    pub(super) fn lineage(&self, id: NodeId) -> impl Iterator<Item = &Item<'a>> {
        std::iter::successors(self.item(id), |item| self.item(item.parent?))
    }
}

/// Collects a node and everything beneath it; an unkeyed node is skipped and its children are
/// held by its nearest keyed ancestor.
fn collect<'a>(node: Node<'a>, parent: Option<NodeId>, items: &mut Vec<Item<'a>>) {
    let id = node.id();
    if let Some(id) = id {
        items.push(Item { node, id, parent });
    }
    for child in node.children() {
        collect(child, id.or(parent), items);
    }
}

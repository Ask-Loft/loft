//! A node held outside a document, with every node beneath it and the edges they write: what a
//! detach returns and an insert takes.

use std::collections::BTreeSet;

use crate::ids::{ElementId, NodeId};
use crate::kind::NodeKind;
use crate::model::edge::Edge;
use crate::model::node::Node;
use crate::model::tree::{
    Component, Constraint, Criterion, Feature, FeatureGroup, Interface, Product, QualityAttribute,
    Requirement, RootComponent, Section,
};

/// A node of any kind, owned. A Component detached from the root keeps its slug as a
/// [`RootComponent`]; one detached from under a Component has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedNode {
    Product(Product),
    FeatureGroup(FeatureGroup),
    Feature(Feature),
    Requirement(Requirement),
    Criterion(Criterion),
    RootComponent(RootComponent),
    Component(Component),
    Constraint(Constraint),
    QualityAttribute(QualityAttribute),
    Section(Section),
    Interface(Interface),
}

impl OwnedNode {
    /// The node, borrowed.
    #[must_use]
    pub fn node(&self) -> Node<'_> {
        match self {
            Self::Product(node) => Node::Product(node),
            Self::FeatureGroup(node) => Node::FeatureGroup(node),
            Self::Feature(node) => Node::Feature(node),
            Self::Requirement(node) => Node::Requirement(node),
            Self::Criterion(node) => Node::Criterion(node),
            Self::RootComponent(node) => Node::Component(&node.component),
            Self::Component(node) => Node::Component(node),
            Self::Constraint(node) => Node::Constraint(node),
            Self::QualityAttribute(node) => Node::QualityAttribute(node),
            Self::Section(node) => Node::Section(node),
            Self::Interface(node) => Node::Interface(node),
        }
    }

    /// The node alone: its own content, every field but the nodes beneath it, which it holds none
    /// of.
    #[must_use]
    pub fn alone(&self) -> Self {
        let mut node = self.clone();
        node.exchange(&mut Children::default());
        node
    }

    /// The node with its own content and the nodes beneath `old`, in `old`'s place: a Component
    /// replacing a root Component keeps its slug, and a root Component replacing a nested one
    /// leaves its slug.
    pub(super) fn adopting(mut self, mut old: Self) -> Self {
        let mut beneath = Children::default();
        old.exchange(&mut beneath);
        self.exchange(&mut Children::default());
        self.exchange(&mut beneath);
        match (self, old) {
            (Self::Component(component), Self::RootComponent(RootComponent { slug, .. })) => {
                Self::RootComponent(RootComponent { slug, component })
            }
            (Self::RootComponent(root), Self::Component(_)) => Self::Component(root.component),
            (node, _) => node,
        }
    }

    /// Swaps the nodes beneath this one with `children`, list by list, for each list its kind
    /// holds.
    fn exchange(&mut self, children: &mut Children) {
        use std::mem::swap;
        let Children {
            sections,
            feature_groups,
            features,
            requirements,
            criteria,
            components,
            constraints,
            quality_attributes,
        } = children;
        match self {
            Self::Product(node) => {
                swap(&mut node.feature_groups, feature_groups);
                swap(&mut node.constraints, constraints);
            }
            Self::FeatureGroup(node) => {
                swap(&mut node.features, features);
                swap(&mut node.constraints, constraints);
                swap(&mut node.quality_attributes, quality_attributes);
            }
            Self::Feature(node) => {
                swap(&mut node.requirements, requirements);
                swap(&mut node.quality_attributes, quality_attributes);
            }
            Self::Requirement(node) => swap(&mut node.criteria, criteria),
            Self::RootComponent(RootComponent {
                component: node, ..
            })
            | Self::Component(node) => {
                swap(&mut node.components, components);
                swap(&mut node.constraints, constraints);
                swap(&mut node.quality_attributes, quality_attributes);
            }
            Self::Interface(node) => {
                swap(&mut node.requirements, requirements);
                swap(&mut node.constraints, constraints);
                swap(&mut node.quality_attributes, quality_attributes);
            }
            Self::Criterion(_)
            | Self::Constraint(_)
            | Self::QualityAttribute(_)
            | Self::Section(_) => {}
        }
        swap(self.sections(), sections);
    }

    /// The Sections beneath a node of any kind.
    fn sections(&mut self) -> &mut Vec<Section> {
        match self {
            Self::Product(node) => &mut node.details.sections,
            Self::FeatureGroup(node) => &mut node.details.sections,
            Self::Feature(node) => &mut node.details.sections,
            Self::Requirement(node) => &mut node.details.sections,
            Self::Criterion(node) => &mut node.details.sections,
            Self::RootComponent(node) => &mut node.component.details.sections,
            Self::Component(node) => &mut node.details.sections,
            Self::Constraint(node) => &mut node.details.sections,
            Self::QualityAttribute(node) => &mut node.details.sections,
            Self::Interface(node) => &mut node.details.sections,
            Self::Section(node) => &mut node.sections,
        }
    }
}

/// The nodes beneath a node, list by list.
#[derive(Default)]
struct Children {
    sections: Vec<Section>,
    feature_groups: Vec<FeatureGroup>,
    features: Vec<Feature>,
    requirements: Vec<Requirement>,
    criteria: Vec<Criterion>,
    components: Vec<Component>,
    constraints: Vec<Constraint>,
    quality_attributes: Vec<QualityAttribute>,
}

/// A node of any kind, cloned. A root Component is cloned as a Component, without its slug.
impl From<Node<'_>> for OwnedNode {
    fn from(node: Node<'_>) -> Self {
        match node {
            Node::Product(node) => Self::Product(node.clone()),
            Node::FeatureGroup(node) => Self::FeatureGroup(node.clone()),
            Node::Feature(node) => Self::Feature(node.clone()),
            Node::Requirement(node) => Self::Requirement(node.clone()),
            Node::Criterion(node) => Self::Criterion(node.clone()),
            Node::Component(node) => Self::Component(node.clone()),
            Node::Constraint(node) => Self::Constraint(node.clone()),
            Node::QualityAttribute(node) => Self::QualityAttribute(node.clone()),
            Node::Section(node) => Self::Section(node.clone()),
            Node::Interface(node) => Self::Interface(node.clone()),
        }
    }
}

macro_rules! owned_from {
    ($($kind:ident),*) => {$(
        impl From<$kind> for OwnedNode {
            fn from(node: $kind) -> Self {
                Self::$kind(node)
            }
        }
    )*};
}

owned_from!(
    Product,
    FeatureGroup,
    Feature,
    Requirement,
    Criterion,
    RootComponent,
    Component,
    Constraint,
    QualityAttribute,
    Section,
    Interface
);

/// A node with every node beneath it, and the edges whose source is one of them, held outside
/// any document. Detaching a node returns one, and inserting one puts all of it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtree(Box<Parts>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Parts {
    node: OwnedNode,
    edges: Vec<Edge>,
}

impl Subtree {
    /// A subtree of `node` and the nodes beneath it, writing no edge.
    #[must_use]
    pub fn new(node: impl Into<OwnedNode>) -> Self {
        Self::with_edges(node.into(), Vec::new())
    }

    pub(super) fn with_edges(node: OwnedNode, edges: Vec<Edge>) -> Self {
        Self(Box::new(Parts { node, edges }))
    }

    /// The subtree's top node, borrowed.
    #[must_use]
    pub fn node(&self) -> Node<'_> {
        self.0.node.node()
    }

    /// The subtree's top node, owned by the subtree.
    #[must_use]
    pub fn owned(&self) -> &OwnedNode {
        &self.0.node
    }

    /// The edges whose source is a node of the subtree.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.0.edges
    }

    #[must_use]
    pub fn kind(&self) -> NodeKind {
        self.node().kind()
    }

    /// The top node's ID; none while it has no key.
    #[must_use]
    pub fn id(&self) -> Option<NodeId> {
        self.node().id()
    }

    /// The top node and the edges, taken apart.
    #[must_use]
    pub fn into_parts(self) -> (OwnedNode, Vec<Edge>) {
        let Parts { node, edges } = *self.0;
        (node, edges)
    }

    /// The ID of every keyed node of the subtree, parents before children.
    #[must_use]
    pub fn ids(&self) -> Vec<NodeId> {
        ids_beneath(self.node())
    }
}

impl<T: Into<OwnedNode>> From<T> for Subtree {
    fn from(node: T) -> Self {
        Self::new(node)
    }
}

/// The ID of `node` and of every keyed node beneath it, parents before children.
pub(super) fn ids_beneath(node: Node<'_>) -> Vec<NodeId> {
    let mut ids = Vec::new();
    node.walk(&mut |each| ids.extend(each.id()));
    ids
}

/// Whether `edge`'s source is one of `ids`.
pub(super) fn sourced_in(edge: &Edge, ids: &BTreeSet<NodeId>) -> bool {
    match edge.source() {
        ElementId::Node(source) => ids.contains(&source),
        ElementId::Decision(_) => false,
    }
}

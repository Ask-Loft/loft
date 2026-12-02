//! The typed edges between a document's elements (F-13, F-14): their kinds, their ends and the
//! role a `subject` edge carries.

use serde::Deserialize;

use crate::base::wire::wire_names;
use crate::identity::Label;
use crate::ids::{ComponentId, DecisionId, ElementId, FeatureId, InterfaceId, ProductId};
use crate::model::decision::NodeRef;

/// The type of an edge (F-13, F-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    Realizes,
    ScopedTo,
    Mentions,
    Subject,
    Provides,
    Requires,
}

impl EdgeKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Realizes => "realizes",
            Self::ScopedTo => "scoped_to",
            Self::Mentions => "mentions",
            Self::Subject => "subject",
            Self::Provides => "provides",
            Self::Requires => "requires",
        }
    }

    /// The field of its source's record that writes an edge of this kind.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::Realizes => "realizes",
            Self::ScopedTo => "scopedTo",
            Self::Mentions => "mentions",
            Self::Subject => "subjects",
            Self::Provides => "provides",
            Self::Requires => "requires",
        }
    }

    /// Whether an edge of this kind may name a node of a copy of another document's Interface.
    #[must_use]
    pub const fn crosses(self) -> bool {
        matches!(
            self,
            Self::Provides | Self::Requires | Self::Mentions | Self::Subject
        )
    }
}

/// The role a `subject` edge carries from a decision to a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubjectRole {
    Affected,
    Outcome,
}

wire_names!(SubjectRole {
    Affected => "affected",
    Outcome => "outcome",
});

/// A typed edge. Each type fixes the kinds at its two ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// A Feature realizes a Component (RQ-49).
    Realizes {
        feature: FeatureId,
        component: ComponentId,
    },
    /// A Component is scoped to a Product (RQ-50).
    ScopedTo {
        component: ComponentId,
        product: ProductId,
    },
    /// Prose of one element refers to another by label (RQ-53).
    Mentions {
        source: ElementId,
        target: ElementId,
    },
    /// A decision names a node as its outcome or as affected (AC-184).
    Subject {
        decision: DecisionId,
        subject: NodeRef,
        role: SubjectRole,
    },
    /// A Component keeps the promise an Interface makes.
    Provides {
        component: ComponentId,
        interface: InterfaceId,
    },
    /// A Component relies on the promise an Interface makes.
    Requires {
        component: ComponentId,
        interface: InterfaceId,
    },
}

/// The far end of an edge: an element, or the former label a `subject` edge may name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeTarget {
    Element(ElementId),
    Former(Label),
}

impl Edge {
    #[must_use]
    pub const fn kind(self) -> EdgeKind {
        match self {
            Self::Realizes { .. } => EdgeKind::Realizes,
            Self::ScopedTo { .. } => EdgeKind::ScopedTo,
            Self::Mentions { .. } => EdgeKind::Mentions,
            Self::Subject { .. } => EdgeKind::Subject,
            Self::Provides { .. } => EdgeKind::Provides,
            Self::Requires { .. } => EdgeKind::Requires,
        }
    }

    #[must_use]
    pub fn source(self) -> ElementId {
        match self {
            Self::Realizes { feature, .. } => feature.into(),
            Self::ScopedTo { component, .. }
            | Self::Provides { component, .. }
            | Self::Requires { component, .. } => component.into(),
            Self::Mentions { source, .. } => source,
            Self::Subject { decision, .. } => decision.into(),
        }
    }

    #[must_use]
    pub fn target(self) -> EdgeTarget {
        let element = |element: ElementId| EdgeTarget::Element(element);
        match self {
            Self::Realizes { component, .. } => element(component.into()),
            Self::ScopedTo { product, .. } => element(product.into()),
            Self::Provides { interface, .. } | Self::Requires { interface, .. } => {
                element(interface.into())
            }
            Self::Mentions { target, .. } => element(target),
            Self::Subject {
                subject: NodeRef::Held(node),
                ..
            } => element(node.into()),
            Self::Subject {
                subject: NodeRef::Former(label),
                ..
            } => EdgeTarget::Former(label),
        }
    }

    #[must_use]
    pub const fn role(self) -> Option<SubjectRole> {
        match self {
            Self::Subject { role, .. } => Some(role),
            _ => None,
        }
    }
}

//! The closed set of node kinds (CON-4), and the kinds of record that have an own record view:
//! a node, a decision, a registry entry or a binding.

use std::fmt;
use std::str::FromStr;

use crate::identity::LabelPrefix;

/// Every kind of node the Format defines. No other kind can be represented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    Product,
    FeatureGroup,
    Feature,
    Requirement,
    Criterion,
    Component,
    Constraint,
    QualityAttribute,
    Section,
    Interface,
}

/// A kind name outside the Format's closed set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a node kind the Format defines")]
pub struct UnknownKind(pub String);

impl NodeKind {
    pub const ALL: [Self; 10] = [
        Self::Product,
        Self::FeatureGroup,
        Self::Feature,
        Self::Requirement,
        Self::Criterion,
        Self::Component,
        Self::Constraint,
        Self::QualityAttribute,
        Self::Section,
        Self::Interface,
    ];

    /// The kind's name as the text form and the content view write it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::FeatureGroup => "feature_group",
            Self::Feature => "feature",
            Self::Requirement => "requirement",
            Self::Criterion => "criterion",
            Self::Component => "component",
            Self::Constraint => "constraint",
            Self::QualityAttribute => "quality_attribute",
            Self::Section => "section",
            Self::Interface => "interface",
        }
    }

    /// The kinds a node of this kind holds as structural children, in the order its child
    /// content hashes list them (AC-606..AC-609). Sections, which any node may hold, follow them
    /// (AC-157, AC-605).
    #[must_use]
    pub const fn child_kinds(self) -> &'static [Self] {
        match self {
            Self::Product => &[Self::FeatureGroup, Self::Constraint],
            Self::FeatureGroup => &[Self::Feature, Self::Constraint, Self::QualityAttribute],
            Self::Feature => &[Self::Requirement, Self::QualityAttribute],
            Self::Requirement => &[Self::Criterion],
            Self::Component => &[Self::Component, Self::Constraint, Self::QualityAttribute],
            Self::Interface => &[Self::Requirement, Self::Constraint, Self::QualityAttribute],
            Self::Criterion | Self::Constraint | Self::QualityAttribute | Self::Section => &[],
        }
    }

    /// Whether a node of this kind may hold a child of `child`'s kind (RQ-74).
    #[must_use]
    pub fn may_contain(self, child: Self) -> bool {
        child == Self::Section || self.child_kinds().contains(&child)
    }

    /// The prefix of the labels this kind receives at publish; a Section receives none.
    #[must_use]
    pub const fn label_prefix(self) -> Option<LabelPrefix> {
        match self {
            Self::Product => Some(LabelPrefix::Product),
            Self::FeatureGroup => Some(LabelPrefix::FeatureGroup),
            Self::Feature => Some(LabelPrefix::Feature),
            Self::Requirement => Some(LabelPrefix::Requirement),
            Self::Criterion => Some(LabelPrefix::Criterion),
            Self::Component => Some(LabelPrefix::Component),
            Self::Constraint => Some(LabelPrefix::Constraint),
            Self::QualityAttribute => Some(LabelPrefix::QualityAttribute),
            Self::Interface => Some(LabelPrefix::Interface),
            Self::Section => None,
        }
    }
}

/// What a node stands under: the document's root, or a node of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParentKind {
    Root,
    Node(NodeKind),
}

impl ParentKind {
    /// Whether a node of `child`'s kind may stand under a parent of this kind: a Product, a
    /// Component or an Interface at the root, and under a node what [`NodeKind::may_contain`]
    /// allows (RQ-74).
    #[must_use]
    pub fn may_contain(self, child: NodeKind) -> bool {
        match self {
            Self::Root => matches!(
                child,
                NodeKind::Product | NodeKind::Component | NodeKind::Interface
            ),
            Self::Node(kind) => kind.may_contain(child),
        }
    }
}

impl fmt::Display for ParentKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root => formatter.write_str("the document's root"),
            Self::Node(kind) => fmt::Display::fmt(kind, formatter),
        }
    }
}

impl fmt::Display for NodeKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for NodeKind {
    type Err = UnknownKind;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == text)
            .ok_or_else(|| UnknownKind(text.to_owned()))
    }
}

/// What an own record is the record of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordKind {
    Node(NodeKind),
    Decision,
    /// An entry of the tag registry.
    Tag,
    /// An entry of the category registry.
    Category,
    /// An entry of the term list.
    Term,
    /// The binding of an element, keyed by the element's key.
    Binding,
}

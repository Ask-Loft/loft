//! Where the parts of each monitoring binding stand in the declaration's file. The declaration
//! itself holds no place: two files that say the same hold one declaration, however each is laid
//! out.

use super::field;
use crate::base::monitoring::{Declaration, MonitoringBinding};
use crate::base::yaml::{Node, Position, Value};

/// A monitoring declaration with the place of each part of its bindings that a finding can stand
/// at, as [`read_declaration_sited`](super::read_declaration_sited) reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitedDeclaration {
    declaration: Declaration,
    /// One for each of the declaration's bindings, in their order.
    places: Vec<BindingPlaces>,
}

impl SitedDeclaration {
    /// The declaration that its reader read from `root` without meeting a fault, and so without
    /// leaving out a binding, an entry or a value.
    pub(super) fn new(declaration: Declaration, root: &Node) -> Self {
        let places = items(root, "bindings").iter().map(BindingPlaces::of);
        Self {
            declaration,
            places: places.collect(),
        }
    }

    #[must_use]
    pub const fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    /// Each monitoring binding with the places of its parts, in the order written.
    pub(crate) fn bindings(&self) -> impl Iterator<Item = (&MonitoringBinding, &BindingPlaces)> {
        self.declaration.bindings.iter().zip(&self.places)
    }

    pub(super) fn into_declaration(self) -> Declaration {
        self.declaration
    }
}

/// Where the parts of one monitoring binding stand, each at its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindingPlaces {
    pub quality_attribute: Position,
}

impl BindingPlaces {
    fn of(binding: &Node) -> Self {
        // A field that the binding leaves out has the place where the binding begins.
        let at = |name| field(binding, name).map_or(binding.position, |value| value.position);
        Self {
            quality_attribute: at("qualityAttribute"),
        }
    }
}

/// The items of the list that the field `name` of `record` holds.
fn items<'a>(record: &'a Node, name: &str) -> &'a [Node] {
    match field(record, name).map(|value| &value.value) {
        Some(Value::Sequence(items)) => items,
        _ => &[],
    }
}

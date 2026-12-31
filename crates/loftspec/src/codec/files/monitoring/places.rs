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

    /// The declaration alone, as [`read_declaration`](super::read_declaration) reads it.
    #[must_use]
    pub const fn declaration(&self) -> &Declaration {
        &self.declaration
    }

    /// Each monitoring binding, in the order written.
    pub(crate) fn bindings(&self) -> impl Iterator<Item = SitedBinding<'_>> {
        let bindings = self.declaration.bindings.iter().zip(&self.places);
        bindings.map(|(binding, places)| SitedBinding {
            declaration: &self.declaration,
            binding,
            places,
        })
    }

    pub(super) fn into_declaration(self) -> Declaration {
        self.declaration
    }
}

/// One monitoring binding, with the declaration that holds it and where its parts stand.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SitedBinding<'a> {
    pub declaration: &'a Declaration,
    pub binding: &'a MonitoringBinding,
    pub places: &'a BindingPlaces,
}

/// Where the parts of one monitoring binding stand, each at its value; a part that the binding
/// leaves out has the place where the binding begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BindingPlaces {
    /// Where the binding begins.
    pub start: Position,
    pub quality_attribute: Position,
    pub event: Position,
    pub reading: Position,
    pub measure: Position,
    pub window: Position,
    /// One for each of the event sources it names.
    pub sources: Vec<Position>,
    pub reads: Vec<ChoicePlaces>,
    pub counts: Vec<ChoicePlaces>,
}

impl BindingPlaces {
    fn of(binding: &Node) -> Self {
        let choices = |name| items(binding, name).iter().map(ChoicePlaces::of).collect();
        let sources = items(binding, "sources").iter();
        Self {
            start: binding.position,
            quality_attribute: place(binding, "qualityAttribute"),
            event: place(binding, "event"),
            reading: place(binding, "reading"),
            measure: place(binding, "measure"),
            window: place(binding, "window"),
            sources: sources.map(|source| source.position).collect(),
            reads: choices("reads"),
            counts: choices("counts"),
        }
    }
}

/// Where the parts of one entry of `reads` or of `counts` stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChoicePlaces {
    pub dimension: Position,
    /// One for each of the values it lists.
    pub values: Vec<Position>,
}

impl ChoicePlaces {
    fn of(choice: &Node) -> Self {
        // An entry holds one of the two.
        let listed = items(choice, "is").iter().chain(items(choice, "not"));
        Self {
            dimension: place(choice, "dimension"),
            values: listed.map(|value| value.position).collect(),
        }
    }
}

/// Where the value of the field `name` of `record` stands, or where the record begins that leaves
/// the field out.
fn place(record: &Node, name: &str) -> Position {
    field(record, name).unwrap_or(record).position
}

/// The items of the list that the field `name` of `record` holds.
fn items<'a>(record: &'a Node, name: &str) -> &'a [Node] {
    match field(record, name).map(|value| &value.value) {
        Some(Value::Sequence(items)) => items,
        _ => &[],
    }
}

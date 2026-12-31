//! The monitoring declaration, `spec/berth.yaml`: what a running system reports about itself,
//! and how each monitored Quality Attribute is read from those reports. It stands beside the
//! document and is no part of it, so its entries are no nodes and have no key. What a monitoring
//! binding names may be declared nowhere: a declaration is held to its shape alone.

mod binding;
mod fit;
mod names;

pub(crate) use binding::Basis;
pub use binding::{Choice, ListedValue, MonitoringBinding, Reading, ReadingName, Values, Window};
pub(crate) use fit::PERCENT;
pub use names::{BindingName, DimensionName, EventKindName, MeasureName, SourceName, Unit};

/// What `spec/berth.yaml` holds, each list in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Declaration {
    pub sources: Vec<EventSource>,
    pub events: Vec<EventKind>,
    pub bindings: Vec<MonitoringBinding>,
}

impl Declaration {
    /// The fields of the declaration in its file.
    pub const FIELDS: &'static [&'static str] = &["sources", "events", "bindings"];
}

/// A system that sends events.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventSource {
    pub name: SourceName,
}

impl EventSource {
    /// The fields of an event source in the declaration's file.
    pub const FIELDS: &'static [&'static str] = &["name"];
}

/// A kind of event: each event of the kind carries a string value for each dimension, which may be
/// empty, and a whole number for each measure, which may be negative.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventKind {
    pub name: EventKindName,
    pub dimensions: Vec<DimensionName>,
    pub measures: Vec<Measure>,
    /// Whether each event may also carry one free text, which the file says with `text: true`.
    pub free_text: bool,
}

impl EventKind {
    /// The fields of an event kind in the declaration's file.
    pub const FIELDS: &'static [&'static str] = &["name", "dimensions", "measures", "text"];
}

/// A whole number that each event of a kind carries, in the unit its name ends in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Measure {
    pub name: MeasureName,
}

impl Measure {
    /// The fields of a measure in the declaration's file.
    pub const FIELDS: &'static [&'static str] = &["name"];
}

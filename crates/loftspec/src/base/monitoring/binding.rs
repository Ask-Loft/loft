//! A monitoring binding: the events it reads, how they become one number, and over what length
//! of time.

use super::names::{BindingName, DimensionName, EventKindName, MeasureName, SourceName};
use crate::base::content::attributes::QualityAggregation;
use crate::base::wire::wire_names;
use crate::ids::QualityAttributeId;

/// How one Quality Attribute is read from the events of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MonitoringBinding {
    pub name: BindingName,
    pub quality_attribute: QualityAttributeId,
    pub event: EventKindName,
    pub reading: Reading,
    pub window: Window,
    /// The number of events read that a window needs before its reading is judged; one where the
    /// binding gives none.
    pub minimum_sample: Option<u64>,
    /// The event sources whose events it reads; empty where the binding names none, and reads
    /// those of the one source that the declaration declares, or no event where it declares more.
    pub sources: Vec<SourceName>,
    /// What chooses the events it reads; empty where it reads every event of the kind.
    pub reads: Vec<Choice>,
}

impl MonitoringBinding {
    /// The fields of a monitoring binding in the declaration's file; [`ReadingName::fields`]
    /// says which of them each reading takes.
    pub const FIELDS: &'static [&'static str] = &[
        "name",
        "qualityAttribute",
        "event",
        "reading",
        "measure",
        "threshold",
        "window",
        "minimumSample",
        "sources",
        "reads",
        "counts",
    ];
}

/// How the events of a window become one number, with what that way needs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reading {
    /// The measure's values, combined as a Quality Attribute's target of the same aggregation
    /// combines them. `P95`, `P99` and `Median` take the smallest value that at least 95%, 99% or
    /// 50% of the values do not exceed, which is always one of them.
    #[non_exhaustive]
    Combined {
        measure: MeasureName,
        aggregation: QualityAggregation,
    },
    /// The percentage of the events read that `counts` chooses.
    #[non_exhaustive]
    Share { counts: Vec<Choice> },
    /// The percentage of the events read whose measure is greater than the threshold.
    #[non_exhaustive]
    ShareOver {
        measure: MeasureName,
        /// In the unit of the measure.
        threshold: i64,
    },
}

impl Reading {
    /// The measure whose values the reading takes; none for the share of the events that `counts`
    /// chooses.
    #[must_use]
    pub const fn measure(&self) -> Option<&MeasureName> {
        match self {
            Self::Combined { measure, .. } | Self::ShareOver { measure, .. } => Some(measure),
            Self::Share { .. } => None,
        }
    }
}

/// What the `reading` of a monitoring binding may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReadingName {
    P95,
    P99,
    Median,
    Mean,
    Maximum,
    Minimum,
    Total,
    Share,
    ShareOver,
}

wire_names!(ReadingName {
    P95 => "p95",
    P99 => "p99",
    Median => "median",
    Mean => "mean",
    Maximum => "maximum",
    Minimum => "minimum",
    Total => "total",
    Share => "share",
    ShareOver => "share_over",
});

impl ReadingName {
    /// The fields that this reading needs, which other readings do not all take.
    #[must_use]
    pub const fn fields(self) -> &'static [&'static str] {
        match self.basis() {
            Basis::Values(_) => &["measure"],
            Basis::Counted => &["counts"],
            Basis::Over => &["measure", "threshold"],
        }
    }

    /// What the reading makes its number of.
    pub(crate) const fn basis(self) -> Basis {
        match self {
            Self::P95 => Basis::Values(QualityAggregation::P95),
            Self::P99 => Basis::Values(QualityAggregation::P99),
            Self::Median => Basis::Values(QualityAggregation::Median),
            Self::Mean => Basis::Values(QualityAggregation::Mean),
            Self::Maximum => Basis::Values(QualityAggregation::Maximum),
            Self::Minimum => Basis::Values(QualityAggregation::Minimum),
            Self::Total => Basis::Values(QualityAggregation::Total),
            Self::Share => Basis::Counted,
            Self::ShareOver => Basis::Over,
        }
    }
}

/// What a reading makes its number of, which settles the fields it needs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Basis {
    /// A measure's values, combined as the aggregation of the reading's own name combines them.
    Values(QualityAggregation),
    /// The events that `counts` chooses.
    Counted,
    /// The events whose measure is over the threshold.
    Over,
}

/// The length of time whose events one reading takes together: a number of whole hours that
/// divides a day into whole windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Window {
    One,
    Two,
    Three,
    Four,
    Six,
    Eight,
    Twelve,
    TwentyFour,
}

wire_names!(Window {
    One => "1h",
    Two => "2h",
    Three => "3h",
    Four => "4h",
    Six => "6h",
    Eight => "8h",
    Twelve => "12h",
    TwentyFour => "24h",
});

/// An entry of `reads` or of `counts`, which chooses events by their value of one dimension. An
/// event is chosen when it matches every entry of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Choice {
    pub dimension: DimensionName,
    pub values: Values,
}

impl Choice {
    /// The fields of an entry in the declaration's file, which holds one of `is` and `not`.
    pub const FIELDS: &'static [&'static str] = &["dimension", "is", "not"];
}

/// The values an entry lists, and whether an event matches by having one of them or by having
/// none of them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Values {
    Is(Vec<ListedValue>),
    Not(Vec<ListedValue>),
}

impl Values {
    /// The values listed, whichever way an event matches by them.
    #[must_use]
    pub fn listed(&self) -> &[ListedValue] {
        match self {
            Self::Is(values) | Self::Not(values) => values,
        }
    }
}

/// One value that an entry lists.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListedValue {
    /// The value itself, which may be empty.
    Exact(String),
    /// Digits and `x`, such as `5xx`, where each `x` stands for any one digit.
    Pattern(String),
}

impl ListedValue {
    /// The value that `text` lists: a pattern where it begins with a digit and holds only
    /// digits and at least one `x`.
    pub(crate) fn new(text: &str) -> Self {
        let pattern = text.starts_with(|first: char| first.is_ascii_digit())
            && text.contains('x')
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'x');
        let kind = if pattern { Self::Pattern } else { Self::Exact };
        kind(text.to_owned())
    }
}

//! A monitoring binding: the events it reads, how they become one number, and over what length
//! of time.

use super::names::{BindingName, DimensionName, EventKindName, MeasureName, SourceName};
use crate::base::content::attributes::QualityAggregation;
use crate::base::wire::wire_names;
use crate::ids::QualityAttributeId;

/// How one Quality Attribute is read from the events of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitoringBinding {
    pub name: BindingName,
    pub quality_attribute: QualityAttributeId,
    pub event: EventKindName,
    pub reading: Reading,
    pub window: Window,
    /// The number of events read that a window needs before its reading is judged.
    pub minimum_sample: Option<u64>,
    /// The event sources whose events it reads; empty where the binding names none, and reads
    /// those of the one source that the declaration declares.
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
pub enum Reading {
    /// The measure's values, combined as a Quality Attribute's target of the same aggregation
    /// combines them. `P95`, `P99` and `Median` take the smallest value that at least 95%, 99% or
    /// 50% of the values do not exceed, which is always one of them.
    Combined {
        measure: MeasureName,
        aggregation: QualityAggregation,
    },
    /// The percentage of the events read that `counts` chooses.
    Share { counts: Vec<Choice> },
    /// The percentage of the events read whose measure is greater than the threshold.
    ShareOver {
        measure: MeasureName,
        /// In the unit of the measure.
        threshold: i64,
    },
}

/// What the `reading` of a monitoring binding may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
        match self {
            Self::Share => &["counts"],
            Self::ShareOver => &["measure", "threshold"],
            _ => &["measure"],
        }
    }

    /// The aggregation of the same name, for a reading that combines a measure's values.
    pub(crate) fn aggregation(self) -> Option<QualityAggregation> {
        QualityAggregation::parse(self.as_str())
    }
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
pub enum Values {
    Is(Vec<ListedValue>),
    Not(Vec<ListedValue>),
}

/// One value that an entry lists.
#[derive(Debug, Clone, PartialEq, Eq)]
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

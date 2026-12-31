//! What a monitoring binding has to agree on with the target of its Quality Attribute: the
//! reading, which the target's aggregation takes, and the unit, so that the number of a window is
//! held against the target's bounds without rounding.

use super::binding::{Basis, Reading, ReadingName};
use super::names::Unit;
use crate::base::content::attributes::{BandKind, QualityAggregation};

/// The unit of a target about a share of the events.
pub(crate) const PERCENT: &str = "%";

impl ReadingName {
    /// The readings that a target of `aggregation` in a band of the kind `band` takes. One settles
    /// such a target, apart from `each` in a band with a bound at either end, which takes one
    /// binding for each of its two. `single` is given by no reading.
    #[must_use]
    pub const fn taken_by(aggregation: QualityAggregation, band: BandKind) -> &'static [Self] {
        match aggregation {
            QualityAggregation::Each => match band {
                BandKind::AtMost => &[Self::Maximum],
                BandKind::AtLeast => &[Self::Minimum],
                BandKind::Exactly | BandKind::Between => &[Self::Maximum, Self::Minimum],
            },
            QualityAggregation::Single => &[],
            QualityAggregation::Minimum => &[Self::Minimum],
            QualityAggregation::Maximum => &[Self::Maximum],
            QualityAggregation::Mean => &[Self::Mean, Self::Share, Self::ShareOver],
            QualityAggregation::Median => &[Self::Median],
            QualityAggregation::P95 => &[Self::P95],
            QualityAggregation::P99 => &[Self::P99],
            QualityAggregation::Total => &[Self::Total],
        }
    }
}

impl Reading {
    /// The name that the declaration's file gives the reading.
    pub(crate) fn name(&self) -> ReadingName {
        let aggregation = match self {
            Self::Share { .. } => return ReadingName::Share,
            Self::ShareOver { .. } => return ReadingName::ShareOver,
            Self::Combined { aggregation, .. } => *aggregation,
        };
        let combines = |name: &&ReadingName| matches!(name.basis(), Basis::Values(combined) if combined == aggregation);
        let mut names = ReadingName::ALL.iter();
        *names
            .find(combines)
            .expect("the reader combines values by a reading's name alone")
    }

    /// Whether a target in `unit`, compared as it is written, agrees with the number that the
    /// reading gives.
    #[must_use]
    pub fn agrees_with(&self, unit: &str) -> bool {
        match self {
            Self::Combined { measure, .. } => measure.unit().agrees_with(unit),
            Self::Share { .. } | Self::ShareOver { .. } => unit == PERCENT,
        }
    }
}

impl Unit {
    /// The units of a target that agree with a measure in this unit, each of them a whole number
    /// of it. None is listed for a number of things, whose target is in the name of the things.
    #[must_use]
    pub const fn target_units(self) -> &'static [&'static str] {
        match self {
            Self::Milliseconds => &["ms", "s", "min", "h"],
            Self::Bytes => &["bytes", "KiB", "MiB", "GiB"],
            Self::Cents => &["cents"],
            Self::Count => &[],
        }
    }

    /// Whether a target in `unit`, compared as it is written, agrees with a measure in this unit.
    #[must_use]
    pub fn agrees_with(self, unit: &str) -> bool {
        match self {
            Self::Milliseconds | Self::Bytes | Self::Cents => self.target_units().contains(&unit),
            Self::Count => {
                let of_another = |other: &Self| other.target_units().contains(&unit);
                unit != PERCENT && !Self::ALL.iter().any(of_another)
            }
        }
    }
}

//! What a monitoring binding has to agree on with the target of its Quality Attribute: the
//! reading, which the target's aggregation takes (`V2-017`), and the unit (`V2-018`).

use super::Judged;
use crate::base::content::attributes::{QualityAggregation, QualityTarget};
use crate::base::monitoring::{PERCENT, Reading, ReadingName, Unit};
use crate::inspect::lint::{Raw, RuleId};

/// The faults of the binding against the target that its number is held against, where there is
/// one.
pub(super) fn check(judged: &Judged<'_>, out: &mut Vec<Raw>) {
    if let Some(target) = judged.target() {
        out.extend(reading(judged, target));
        out.extend(unit(judged, target));
    }
}

/// `V2-017`: the aggregation of `target` does not take the binding's reading.
fn reading(judged: &Judged<'_>, target: &QualityTarget) -> Option<Raw> {
    let band = target.band.kind();
    let taken = ReadingName::taken_by(target.aggregation, band);
    let reading = judged.binding.reading.name();
    if taken.contains(&reading) {
        return None;
    }
    let under = if target.aggregation == QualityAggregation::Each {
        format!(" under a band of the kind `{}`", band.as_str())
    } else {
        String::new()
    };
    let taken: Vec<&str> = taken.iter().map(|name| name.as_str()).collect();
    let message = format!(
        "The aggregation `{}`{under} takes the reading {}, not `{}`.",
        target.aggregation.as_str(),
        listed(&taken, "or"),
        reading.as_str()
    );
    Some(judged.raw(RuleId::V2017, judged.places.reading, message))
}

/// `V2-018`: the number that the binding's reading gives does not agree with the unit of `target`.
fn unit(judged: &Judged<'_>, target: &QualityTarget) -> Option<Raw> {
    let (reading, unit) = (&judged.binding.reading, target.unit.as_str());
    if reading.agrees_with(unit) {
        return None;
    }
    let (position, given) = match reading {
        Reading::Combined { measure, .. } => {
            (judged.places.measure, measured(measure.unit(), unit))
        }
        Reading::Share { .. } | Reading::ShareOver { .. } => {
            let share = reading.name().as_str();
            let given = format!("and the reading `{share}` gives `{PERCENT}`");
            (judged.places.reading, given)
        }
    };
    let message = format!("The target is in `{unit}`, {given}.");
    Some(judged.raw(RuleId::V2018, position, message))
}

/// What a finding says of a measure in `measure`, which does not agree with a target in `unit`.
fn measured(measure: Unit, unit: &str) -> String {
    if unit == PERCENT {
        return "which the readings `share` and `share_over` alone give".to_owned();
    }
    let end = measure.as_str();
    match measure.target_units() {
        [] => {
            format!(
                "and a measure in `_{end}` agrees with the name of what it counts, such as `rows`"
            )
        }
        units => {
            let units = listed(units, "and");
            format!("and a measure in `_{end}` agrees with {units} alone")
        }
    }
}

/// `names` as code, listed in words with `last` before the last one.
fn listed(names: &[&str], last: &str) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match names.split_last() {
        Some((end, before)) if !before.is_empty() => format!("{} {last} {end}", before.join(", ")),
        _ => names.concat(),
    }
}

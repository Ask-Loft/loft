//! What a monitoring binding has to agree on with the target of its Quality Attribute: the
//! reading, which the target's aggregation takes (`V2-017`), and the unit (`V2-018`).

use super::{Judged, taken};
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
    let taken = taken(target);
    let reading = judged.binding.reading.name();
    if taken.contains(&reading) {
        return None;
    }
    let under = if target.aggregation == QualityAggregation::Each {
        format!(
            " under a band of the kind `{}`",
            target.band.kind().as_str()
        )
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
    Some(judged.raw(RuleId::V2017, "reading", judged.places.reading, message))
}

/// `V2-018`: the number that the binding's reading gives does not agree with the unit of `target`.
fn unit(judged: &Judged<'_>, target: &QualityTarget) -> Option<Raw> {
    let reading = &judged.binding.reading;
    if reading.agrees_with(&target.unit) {
        return None;
    }
    let (field, position, given) = match reading {
        Reading::Combined { measure, .. } => {
            let given = measured(measure.unit(), target);
            ("measure", judged.places.measure, given)
        }
        Reading::Share { .. } | Reading::ShareOver { .. } => {
            let share = reading.name().as_str();
            let given = format!("and the reading `{share}` gives `{PERCENT}`");
            ("reading", judged.places.reading, given)
        }
    };
    // One character that does not show would leave two units that read alike.
    let unit = target.unit.escape_debug();
    let message = format!("The target is in `{unit}`, {given}.");
    Some(judged.raw(RuleId::V2018, field, position, message))
}

/// What a finding says of a measure in `measure`, which does not agree with the unit of `target`.
/// No measure gives a percentage, and where the aggregation takes no reading that does, it is the
/// target that has to change.
fn measured(measure: Unit, target: &QualityTarget) -> String {
    if target.unit == PERCENT {
        let gives = "which the readings `share` and `share_over` alone give";
        if taken(target).contains(&ReadingName::Share) {
            return gives.to_owned();
        }
        let aggregation = target.aggregation.as_str();
        return format!("{gives}, and the aggregation `{aggregation}` takes neither");
    }
    let end = measure.as_str();
    let agreeing = match measure.target_units() {
        [] => "the name of what it counts, such as `rows`".to_owned(),
        units => format!("{} alone", listed(units, "and")),
    };
    format!("and a measure in `_{end}` agrees with {agreeing}")
}

/// `names` as code, listed in words with `last` before the last one.
fn listed(names: &[&str], last: &str) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match names.split_last() {
        Some((end, before)) if !before.is_empty() => format!("{} {last} {end}", before.join(", ")),
        _ => names.concat(),
    }
}

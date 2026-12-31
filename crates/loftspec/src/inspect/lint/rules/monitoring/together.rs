//! `V2-019`: the monitoring bindings of one Quality Attribute that do not go together, so that
//! none of them applies. They are read over one window, and where the aggregation takes both the
//! largest value and the smallest one, each has a binding. A binding at fault counts as it is
//! written, so that putting a name right brings up no second finding.

use std::collections::BTreeMap;

use super::Judged;
use crate::base::monitoring::ReadingName;
use crate::ids::QualityAttributeId;
use crate::inspect::lint::{Raw, RuleId};

/// The faults of a declaration's `bindings`, in its order, between those of one Quality Attribute
/// that readings are held against.
pub(super) fn check(bindings: &[Judged<'_>], out: &mut Vec<Raw>) {
    let mut together: BTreeMap<QualityAttributeId, Vec<&Judged<'_>>> = BTreeMap::new();
    for judged in bindings.iter().filter(|judged| judged.target().is_some()) {
        let attribute = judged.binding.quality_attribute;
        together.entry(attribute).or_default().push(judged);
    }
    for bindings in together.values() {
        out.extend(windows(bindings));
        out.extend(missing(bindings));
    }
}

/// Each of `bindings` whose window differs from the first one's.
fn windows(bindings: &[&Judged<'_>]) -> impl Iterator<Item = Raw> {
    let first = bindings[0].binding;
    let others = bindings
        .iter()
        .filter(|one| one.binding.window != first.window);
    others.map(|judged| {
        let message = format!(
            "The window `{}` differs from the `{}` of `{}`, the Quality Attribute's first \
             monitoring binding, so none of its monitoring bindings applies.",
            judged.binding.window.as_str(),
            first.window.as_str(),
            first.name.as_str()
        );
        judged.raw(RuleId::V2019, "window", judged.places.window, message)
    })
}

/// The one of the two readings that the Quality Attribute of `bindings` takes that none of them
/// has, at the first that has the other one.
fn missing(bindings: &[&Judged<'_>]) -> Option<Raw> {
    use ReadingName::{Maximum, Minimum};
    let target = bindings[0].target()?;
    let taken = ReadingName::taken_by(target.aggregation, target.band.kind());
    if !(taken.contains(&Maximum) && taken.contains(&Minimum)) {
        return None;
    }
    let having = |name| {
        let mut bindings = bindings.iter();
        bindings.find(|judged| judged.binding.reading.name() == name)
    };
    let (judged, lacks) = match (having(Maximum), having(Minimum)) {
        (Some(largest), None) => (largest, Minimum),
        (None, Some(smallest)) => (smallest, Maximum),
        _ => return None,
    };
    let message = format!(
        "The Quality Attribute needs a monitoring binding with the reading `{}` as well, so none \
         of its monitoring bindings applies.",
        lacks.as_str()
    );
    Some(judged.raw(RuleId::V2019, "reading", judged.places.reading, message))
}

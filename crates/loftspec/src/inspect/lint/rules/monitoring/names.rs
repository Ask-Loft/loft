//! `V2-016`: a name in a monitoring binding that its declaration does not declare, or, where more
//! than one event source is declared, none named at all.

use super::Judged;
use crate::base::monitoring::{DimensionName, EventKind};
use crate::inspect::lint::{Raw, RuleId};

/// Each name that the binding gives and its declaration does not declare. Nothing says which
/// measures and dimensions an undeclared event kind would have, so what the binding names of it is
/// left alone.
pub(super) fn check(judged: &Judged<'_>, out: &mut Vec<Raw>) {
    let event = &judged.binding.event;
    let mut kinds = judged.declaration.events.iter();
    if let Some(kind) = kinds.find(|kind| kind.name == *event) {
        of_the_event(judged, kind, out);
    } else {
        let event = event.as_str();
        let message = format!("The declaration declares no event kind `{event}`.");
        out.push(judged.raw(RuleId::V2016, "event", judged.places.event, message));
    }
    sources(judged, out);
}

/// The measure and each dimension that the binding names and `kind`, its event kind, does not
/// declare.
fn of_the_event(judged: &Judged<'_>, kind: &EventKind, out: &mut Vec<Raw>) {
    if let Some(measure) = judged.binding.reading.measure()
        && !kind.measures.iter().any(|known| known.name == *measure)
    {
        let (kind, measure) = (kind.name.as_str(), measure.as_str());
        let message = format!("The event kind `{kind}` declares no measure `{measure}`.");
        out.push(judged.raw(RuleId::V2016, "measure", judged.places.measure, message));
    }
    for entry in judged.entries() {
        let dimension = &entry.choice.dimension;
        if !kind.dimensions.contains(dimension) {
            let (path, position) = (entry.path(), entry.places.dimension);
            let message = no_dimension(kind, dimension);
            out.push(judged.raw(RuleId::V2016, &path, position, message));
        }
    }
}

/// Each event source that the binding names and the declaration does not declare, or that it
/// names none where more than one is declared.
fn sources(judged: &Judged<'_>, out: &mut Vec<Raw>) {
    let declared = &judged.declaration.sources;
    let named = &judged.binding.sources;
    for (name, position) in named.iter().zip(&judged.places.sources) {
        if !declared.iter().any(|source| source.name == *name) {
            let name = name.as_str();
            let message = format!("The declaration declares no event source `{name}`.");
            let path = format!("sources.{name}");
            out.push(judged.raw(RuleId::V2016, &path, *position, message));
        }
    }
    if named.is_empty() && declared.len() > 1 {
        let message = "The declaration declares more than one event source, and the monitoring \
                       binding names none of them in `sources`.";
        let start = judged.places.start;
        out.push(judged.raw(RuleId::V2016, "sources", start, message.to_owned()));
    }
}

/// What a finding says of `dimension`, which `kind` does not declare.
fn no_dimension(kind: &EventKind, dimension: &DimensionName) -> String {
    let (name, dimension) = (kind.name.as_str(), dimension.as_str());
    let undeclared = format!("The event kind `{name}` declares no dimension `{dimension}`");
    if kind.free_text && dimension == "text" {
        return format!(
            "{undeclared}: its `text: true` is a free text, by which no monitoring binding chooses \
             events."
        );
    }
    format!("{undeclared}.")
}

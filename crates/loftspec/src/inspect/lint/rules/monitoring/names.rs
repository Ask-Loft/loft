//! `V2-016`: a name in a monitoring binding that its declaration does not declare, or, where more
//! than one event source is declared, none named at all.

use super::Judged;
use crate::base::monitoring::{DimensionName, EventKind};
use crate::inspect::lint::{Raw, RuleId};

/// Each name that the binding gives and its declaration does not declare. An event kind that is
/// not declared has no measures and no dimensions to compare, so what the binding names of it is
/// left alone.
pub(super) fn check(judged: &Judged<'_>, out: &mut Vec<Raw>) {
    let mut report = |position, message| out.push(judged.raw(RuleId::V2016, position, message));
    let (declaration, binding, places) = (judged.declaration, judged.binding, judged.places);
    let mut kinds = declaration.events.iter();
    if let Some(kind) = kinds.find(|kind| kind.name == binding.event) {
        if let Some(measure) = binding.reading.measure()
            && !kind.measures.iter().any(|known| known.name == *measure)
        {
            let (kind, measure) = (kind.name.as_str(), measure.as_str());
            let message = format!("The event kind `{kind}` declares no measure `{measure}`.");
            report(places.measure, message);
        }
        for (choice, places) in judged.choices() {
            if !kind.dimensions.contains(&choice.dimension) {
                report(places.dimension, no_dimension(kind, &choice.dimension));
            }
        }
    } else {
        let event = binding.event.as_str();
        let message = format!("The declaration declares no event kind `{event}`.");
        report(places.event, message);
    }
    for (source, position) in binding.sources.iter().zip(&places.sources) {
        if !declaration
            .sources
            .iter()
            .any(|known| known.name == *source)
        {
            let source = source.as_str();
            let message = format!("The declaration declares no event source `{source}`.");
            report(*position, message);
        }
    }
    if binding.sources.is_empty() && declaration.sources.len() > 1 {
        let message = "The declaration declares more than one event source, and the monitoring \
                       binding names none of them in `sources`.";
        report(places.start, message.to_owned());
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

//! The rules of monitoring bindings, which judge each binding of `spec/berth.yaml` against the
//! declaration and the document beside it: whether the Quality Attribute it names takes one
//! (`V2-015`), whether the declaration declares each name it gives (`V2-016`), whether its reading
//! and its unit fit the target (`V2-017`, `V2-018`), and whether the bindings of one Quality
//! Attribute go together (`V2-019`). A binding that they report does not apply, and reads no
//! events. One more reports a listed value that looks like a pattern and is none (`V2-020`).

mod fit;
mod names;
mod patterns;
mod together;

use crate::base::content::attributes::{QualityTarget, VerificationFate};
use crate::base::monitoring::{
    Choice, Declaration, MeasureName, MonitoringBinding, Reading, ReadingName,
};
use crate::base::yaml::{Location, Position};
use crate::codec::{BindingPlaces, ChoicePlaces, Site, SitedBinding, SitedDeclaration};
use crate::identity::Key;
use crate::inspect::lint::context::Context;
use crate::inspect::lint::{Raw, RuleId};
use crate::model::copy::Foreign;
use crate::model::node::Node;
use crate::model::tree::QualityAttribute;
use crate::paths::{MONITORING, SpecPath};

/// A monitoring binding as the rules judge it: the declaration that holds it, where its parts
/// stand, and the Quality Attribute it names, none where the document holds no such one.
struct Judged<'a> {
    declaration: &'a Declaration,
    binding: &'a MonitoringBinding,
    places: &'a BindingPlaces,
    attribute: Option<&'a QualityAttribute>,
}

impl<'a> Judged<'a> {
    fn of(sited: SitedBinding<'a>, context: &Context<'a>) -> Self {
        let item = context.item(sited.binding.quality_attribute.into());
        Self {
            declaration: sited.declaration,
            binding: sited.binding,
            places: sited.places,
            attribute: item.and_then(|item| match item.node {
                Node::QualityAttribute(attribute) => Some(attribute),
                _ => None,
            }),
        }
    }

    /// A finding of `rule` about the part of the binding at `path`, which stands at `position` of
    /// the declaration's file. The path leads from the binding to the field at fault and, where
    /// the field is a list, to the entry, so that no two faults of one rule share a term.
    fn raw(&self, rule: RuleId, path: &str, position: Position, message: String) -> Raw {
        let site = Site {
            path: SpecPath::new(MONITORING),
            location: Some(Location::At(position)),
        };
        Raw::new(rule, vec![self.binding.quality_attribute.key()], message)
            .at(site)
            .term(format!("{}.{path}", self.binding.name.as_str()))
    }

    /// The target that the binding's number is held against: none where the document holds no such
    /// Quality Attribute, or one whose aggregation no reading gives.
    fn target(&self) -> Option<&QualityTarget> {
        let target = &self.attribute?.target;
        (!taken(target).is_empty()).then_some(target)
    }

    /// The measure whose values the binding reads; none for the share of the events that `counts`
    /// chooses.
    const fn measure(&self) -> Option<&MeasureName> {
        match &self.binding.reading {
            Reading::Combined { measure, .. } | Reading::ShareOver { measure, .. } => Some(measure),
            Reading::Share { .. } => None,
        }
    }

    /// Each entry of the binding's `reads`, then of its `counts`.
    fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        let counts: &[Choice] = match &self.binding.reading {
            Reading::Share { counts } => counts,
            Reading::Combined { .. } | Reading::ShareOver { .. } => &[],
        };
        let of = |field| {
            move |(choice, places)| Entry {
                field,
                choice,
                places,
            }
        };
        let reads = self.binding.reads.iter().zip(&self.places.reads);
        let counts = counts.iter().zip(&self.places.counts);
        reads.map(of("reads")).chain(counts.map(of("counts")))
    }
}

/// One entry of a binding's `reads` or `counts`, with the places of its parts.
struct Entry<'a> {
    /// The field that holds the entry.
    field: &'static str,
    choice: &'a Choice,
    places: &'a ChoicePlaces,
}

impl Entry<'_> {
    /// The path from the binding to the entry.
    fn path(&self) -> String {
        format!("{}.{}", self.field, self.choice.dimension.as_str())
    }
}

/// The readings that the aggregation of `target` takes in its band, which are none for `single`.
fn taken(target: &QualityTarget) -> &'static [ReadingName] {
    ReadingName::taken_by(target.aggregation, target.band.kind())
}

pub(super) fn check(context: &Context<'_>, declaration: &SitedDeclaration, out: &mut Vec<Raw>) {
    let bindings = declaration.bindings();
    let bindings: Vec<Judged<'_>> = bindings.map(|sited| Judged::of(sited, context)).collect();
    for judged in &bindings {
        out.extend(takes_none(context, judged));
        names::check(judged, out);
        fit::check(judged, out);
        patterns::check(judged, out);
    }
    together::check(&bindings, out);
}

/// `V2-015`: the binding gives the key of no Quality Attribute that takes one.
fn takes_none(context: &Context<'_>, judged: &Judged<'_>) -> Option<Raw> {
    let message = match judged.attribute {
        Some(attribute) => refusal(attribute)?,
        None => stranger(context, judged.binding.quality_attribute.key()),
    };
    let position = judged.places.quality_attribute;
    Some(judged.raw(RuleId::V2015, "qualityAttribute", position, message))
}

/// Each reason why `attribute` takes no monitoring binding; none where it takes one.
fn refusal(attribute: &QualityAttribute) -> Option<String> {
    let mut reasons = Vec::new();
    let fate = attribute.verification_fate;
    if fate != Some(VerificationFate::Monitored) {
        let fate = fate.map_or("left out".to_owned(), |fate| format!("`{}`", fate.as_str()));
        reasons.push(format!("its `verificationFate` is {fate}, not `monitored`"));
    }
    if taken(&attribute.target).is_empty() {
        let aggregation = attribute.target.aggregation.as_str();
        reasons.push(format!("its aggregation is `{aggregation}`"));
    }
    (!reasons.is_empty()).then(|| {
        let reasons = reasons.join(", and ");
        format!("The Quality Attribute takes no monitoring binding: {reasons}.")
    })
}

/// What carries `key`, the key of no Quality Attribute of the document.
fn stranger(context: &Context<'_>, key: Key) -> String {
    if let Some(item) = context.items().find(|item| item.id.key() == key) {
        let kind = item.id.kind();
        return format!("The node with this key is of the kind `{kind}`, not a Quality Attribute.");
    }
    match Foreign::of(&context.document().copies).copy(key) {
        Some(copy) => format!(
            "The node with this key is of another document, `{}`; a monitoring binding reads a \
             Quality Attribute of its own document.",
            copy.handle
        ),
        None => "No Quality Attribute of the document has this key.".to_owned(),
    }
}

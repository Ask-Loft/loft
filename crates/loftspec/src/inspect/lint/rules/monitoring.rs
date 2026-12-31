//! The rules of monitoring bindings, which judge each binding of `spec/berth.yaml` against the
//! declaration and the document beside it: whether the Quality Attribute it names takes one
//! (`V2-015`). A binding that they report does not apply, and reads no events.

use crate::base::content::attributes::{QualityAggregation, VerificationFate};
use crate::base::monitoring::MonitoringBinding;
use crate::base::yaml::{Location, Position};
use crate::codec::{BindingPlaces, Site, SitedDeclaration};
use crate::identity::Key;
use crate::inspect::lint::context::Context;
use crate::inspect::lint::{Raw, RuleId};
use crate::model::node::Node;
use crate::model::tree::QualityAttribute;
use crate::paths::{MONITORING, SpecPath};

/// A monitoring binding, where its parts stand, and the Quality Attribute it names, none where
/// the document holds no such one.
struct Judged<'a> {
    binding: &'a MonitoringBinding,
    places: &'a BindingPlaces,
    attribute: Option<&'a QualityAttribute>,
}

impl Judged<'_> {
    /// A finding of `rule` about the binding, at `position` of the declaration's file.
    fn raw(&self, rule: RuleId, position: Position, message: String) -> Raw {
        let site = Site {
            path: SpecPath::new(MONITORING),
            location: Some(Location::At(position)),
        };
        Raw::new(rule, vec![self.binding.quality_attribute.key()], message)
            .at(site)
            .term(self.binding.name.as_str())
    }
}

pub(super) fn check(context: &Context<'_>, declaration: &SitedDeclaration, out: &mut Vec<Raw>) {
    for (binding, places) in declaration.bindings() {
        let item = context.item(binding.quality_attribute.into());
        let judged = Judged {
            binding,
            places,
            attribute: item.and_then(|item| match item.node {
                Node::QualityAttribute(attribute) => Some(attribute),
                _ => None,
            }),
        };
        out.extend(takes_none(context, &judged));
    }
}

/// `V2-015`: the binding gives the key of no Quality Attribute that takes one.
fn takes_none(context: &Context<'_>, judged: &Judged<'_>) -> Option<Raw> {
    let message = match judged.attribute {
        Some(attribute) => refusal(attribute)?,
        None => stranger(context, judged.binding.quality_attribute.key()),
    };
    Some(judged.raw(RuleId::V2015, judged.places.quality_attribute, message))
}

/// Each reason why `attribute` takes no monitoring binding; none where it takes one.
fn refusal(attribute: &QualityAttribute) -> Option<String> {
    let mut reasons = Vec::new();
    let fate = attribute.verification_fate;
    if fate != Some(VerificationFate::Monitored) {
        let fate = fate.map_or("left out".to_owned(), |fate| format!("`{}`", fate.as_str()));
        reasons.push(format!("its `verificationFate` is {fate}, not `monitored`"));
    }
    if attribute.target.aggregation == QualityAggregation::Single {
        reasons.push("its aggregation is `single`".to_owned());
    }
    let reasons = (!reasons.is_empty()).then(|| reasons.join(", and "))?;
    Some(format!(
        "The Quality Attribute takes no monitoring binding: {reasons}."
    ))
}

/// What carries `key`, the key of no Quality Attribute of the document.
fn stranger(context: &Context<'_>, key: Key) -> String {
    if let Some(item) = context.items().find(|item| item.id.key() == key) {
        let kind = item.id.kind();
        return format!("The node with this key is of the kind `{kind}`, not a Quality Attribute.");
    }
    let mut copies = context.document().copies.iter();
    match copies.find(|copy| copy.keys().contains(&key)) {
        Some(copy) => format!(
            "The node with this key is of another document, `{}`; a monitoring binding reads a \
             Quality Attribute of its own document.",
            copy.handle
        ),
        None => "No Quality Attribute of the document has this key.".to_owned(),
    }
}

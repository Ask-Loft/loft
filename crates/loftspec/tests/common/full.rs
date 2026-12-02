//! The full document: the small document with every optional field of every record filled, for
//! the tests that read the order of a written record's fields.

use loftspec::base::content::attributes::{Boundary, ConservationKind};
use loftspec::base::names::TagName;
use loftspec::canonical::Digest;
use loftspec::ids::{
    AuthoredStateId, ComponentId, ConstraintId, CriterionId, DecisionId, DocumentId, ElementId,
    FeatureGroupId, FeatureId, InterfaceId, ProductId, QualityAttributeId, RequirementId,
    SectionId,
};
use loftspec::model::bindings::LabelChange;
use loftspec::model::decision::StateKind;
use loftspec::model::document::{DerivedFrom, Document, OtherDocument};
use loftspec::model::edge::Edge;
use loftspec::model::tree::{Details, Section};

use super::{component, key, label, section, slug, small_document};

/// A Section numbered `n` holding one child Section numbered `n + 1`.
fn notes(n: u32) -> Section {
    Section {
        sections: vec![section(n + 1, "Detail", "A nested Section.")],
        ..section(n, "Notes", "A Section.")
    }
}

/// A body, a tag and a Section numbered `n`.
fn details(n: u32) -> Details {
    Details {
        body: Some("A body.".to_owned()),
        tags: vec![TagName::parse("identity").unwrap()],
        sections: vec![notes(n)],
        ext: loftspec::base::content::ext::Ext::new(),
    }
}

/// The small document's nodes, each with a body, a tag and a Section.
fn fill_products(document: &mut Document) {
    let product = &mut document.products[0];
    product.details = details(40);
    let mut constraint = document.components[0].constraints[0].clone();
    constraint.id = Some(ConstraintId::new(key(42)));
    constraint.details = details(43);
    constraint.conservation_kind = Some(ConservationKind::Cap);
    product.constraints = vec![constraint];
    let group = &mut product.feature_groups[0];
    group.details = details(45);
    let mut quality = group.features[0].quality_attributes[0].clone();
    quality.id = Some(QualityAttributeId::new(key(80)));
    quality.details = details(81);
    group.quality_attributes = vec![quality];
    let feature = &mut group.features[0];
    feature.details = details(47);
    feature.quality_attributes[0].details = details(49);
    let requirement = &mut feature.requirements[0];
    requirement.details = details(51);
    requirement.criteria[0].details = details(53);
}

fn fill_components(document: &mut Document) {
    let root = &mut document.components[0];
    root.details = details(55);
    root.boundary = Some(Boundary::Private);
    root.constraints[0].details = details(57);
    root.constraints[0].conservation_kind = Some(ConservationKind::Cap);
    root.quality_attributes[0].details = details(59);
    let mut nested = component(key(61), "Key parser");
    nested.details = details(62);
    root.components = vec![nested];
}

/// An Interface (key 0x1d0) holding a Requirement (key 0x1d3) with a criterion (key 0x1d4), a
/// Constraint (key 0x1d5) and a Quality Attribute (key 0x1d6), each with a body, a tag and a
/// Section.
fn fill_interfaces(document: &mut Document) {
    let mut constraint = document.components[0].constraints[0].clone();
    constraint.id = Some(ConstraintId::new(key(0x1d5)));
    constraint.details = details(0x1d7);
    let mut quality = document.components[0].quality_attributes[0].clone();
    quality.id = Some(QualityAttributeId::new(key(0x1d6)));
    quality.details = details(0x1d9);
    let mut requirement =
        document.products[0].feature_groups[0].features[0].requirements[0].clone();
    requirement.id = Some(RequirementId::new(key(0x1d3)));
    requirement.details = details(0x1db);
    requirement.criteria.truncate(1);
    requirement.criteria[0].id = Some(CriterionId::new(key(0x1d4)));
    requirement.criteria[0].details = details(0x1dd);
    let mut lookup = super::interfaces::interface(key(0x1d0), "Document lookup", vec![requirement]);
    lookup.details = details(0x1d1);
    lookup.constraints = vec![constraint];
    lookup.quality_attributes = vec![quality];
    document.interfaces = vec![lookup];
}

/// A `mentions` edge from every node kind and from the decision, each to the Requirement or,
/// from the Requirement, to the root Component.
fn mentions() -> Vec<Edge> {
    let requirement: ElementId = RequirementId::new(key(4)).into();
    let sources: [ElementId; 11] = [
        ProductId::new(key(1)).into(),
        FeatureGroupId::new(key(2)).into(),
        FeatureId::new(key(3)).into(),
        ConstraintId::new(key(42)).into(),
        QualityAttributeId::new(key(10)).into(),
        ComponentId::new(key(6)).into(),
        ComponentId::new(key(61)).into(),
        QualityAttributeId::new(key(8)).into(),
        SectionId::new(key(40)).into(),
        InterfaceId::new(key(0x1d0)).into(),
        DecisionId::new(key(20)).into(),
    ];
    let mut edges: Vec<Edge> = sources
        .into_iter()
        .map(|source| Edge::Mentions {
            source,
            target: requirement,
        })
        .collect();
    edges.push(Edge::Mentions {
        source: RequirementId::new(key(4)).into(),
        target: ComponentId::new(key(6)).into(),
    });
    edges
}

/// The small document with every optional field of every record kind filled: each node has a
/// body, a tag, a Section with a child Section and a mention; the root Component holds a nested
/// Component and a boundary; an Interface holds a Requirement, a Constraint and a Quality
/// Attribute; a Constraint has a conservation kind; the decision mentions a node;
/// the manifest names a publish branch, marks the document connected, names its remote and
/// names the state it was derived from; the Requirement's binding holds a withdrawn label; and a departed decision's
/// binding (key 90, `ADR-5`) holds an alias, a withdrawn label and the state its last publish
/// recorded.
pub fn full_document() -> Document {
    let mut document = small_document();
    fill_products(&mut document);
    fill_components(&mut document);
    fill_interfaces(&mut document);
    document.edges.extend(mentions());
    document.publish_branch = Some("release".to_owned());
    document.connected = true;
    document.remote = Some("https://remote.example/documents/one".to_owned());
    document.documents.push(other_document("format", 80));
    document.derived_from = Some(DerivedFrom {
        authored_state_id: AuthoredStateId::new(key(70)),
        content_address: "ab".repeat(32).parse::<Digest>().unwrap(),
        publish_sequence: 3,
    });
    document
        .bindings
        .change(
            RequirementId::new(key(4)),
            LabelChange::AddWithdrawn(label("RQ-7")),
        )
        .unwrap();
    depart_a_decision(&mut document);
    document
}

/// An entry of `documents` under `handle`, for the document keyed `n`, on its own remote.
pub fn other_document(handle: &str, n: u32) -> OtherDocument {
    OtherDocument {
        handle: slug(handle),
        key: DocumentId::new(key(n)),
        remote: format!("https://remote.example/documents/{handle}"),
    }
}

/// Binds key 90 as the decision `ADR-5`, aliased `ADR-4` and withdrawn `ADR-3`, accepted with the
/// history `cd…cd` at its last publish, then marks it departed.
fn depart_a_decision(document: &mut Document) {
    let gone = DecisionId::new(key(90));
    let bindings = &mut document.bindings;
    bindings.bind(gone, label("ADR-5")).unwrap();
    bindings
        .change(gone, LabelChange::AddAlias(label("ADR-4")))
        .unwrap();
    bindings
        .change(gone, LabelChange::AddWithdrawn(label("ADR-3")))
        .unwrap();
    let history = "cd".repeat(32).parse::<Digest>().unwrap();
    bindings
        .change(
            gone,
            LabelChange::Published {
                state: Some(StateKind::Accepted),
                history: Some(history),
            },
        )
        .unwrap();
    bindings.change(gone, LabelChange::Depart).unwrap();
}

/// The full document's files.
pub fn full_files() -> loftspec::codec::Files {
    loftspec::codec::write(&full_document())
}

/// The full document with its nested Component filled as well: a boundary, a Product it is
/// scoped to, a Component of its own (key 66), a Constraint (key 64) and a Quality Attribute
/// (key 65).
pub fn full_nested_document() -> Document {
    let mut document = full_document();
    let root = &mut document.components[0].component;
    let mut constraint = root.constraints[0].clone();
    constraint.id = Some(ConstraintId::new(key(64)));
    constraint.details = Details::default();
    let mut quality = root.quality_attributes[0].clone();
    quality.id = Some(QualityAttributeId::new(key(65)));
    quality.details = Details::default();
    let nested = &mut root.components[0];
    nested.boundary = Some(Boundary::External);
    nested.components = vec![component(key(66), "Key reader")];
    nested.constraints = vec![constraint];
    nested.quality_attributes = vec![quality];
    document.edges.push(Edge::ScopedTo {
        component: ComponentId::new(key(61)),
        product: ProductId::new(key(1)),
    });
    document
}

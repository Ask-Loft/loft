//! Converting a v1 export's links and decisions (F-13): `realizes` and `scoped_to` edges,
//! Architecture Decisions with their elements and `subject` edges, and the derived-from record.

use loftspec::base::content::attributes::Boundary;
use loftspec::canonical::Digest;
use loftspec::identity::Label;
use loftspec::ids::{
    AuthoredStateId, ComponentId, CriterionId, DecisionId, ElementId, FeatureId, NodeId, OptionId,
    ProductId, RequirementId,
};
use loftspec::interop::convert::v1::{Conversion, ConvertError, Finding};
use loftspec::model::decision::{ConsequenceKind, DecisionState, DriverPayload, NodeRef, Rating};
use loftspec::model::document::DerivedFrom;
use loftspec::model::edge::{Edge, SubjectRole};
use loftspec::model::hash::{hash_document, hash_indexed_with_views};
use loftspec::model::index::Indexed;
use serde_json::json;

use crate::common::NESTED_FENCES;
use crate::common::convert::v1::{convert_value, full_export, hash, key, uuid};

fn edges(conversion: &Conversion) -> &[Edge] {
    &conversion.document.edges
}

#[test]
fn each_realization_link_is_a_realizes_edge() {
    let conversion = convert_value(&full_export()).unwrap();
    let realizes: Vec<&Edge> = edges(&conversion)
        .iter()
        .filter(|edge| matches!(edge, Edge::Realizes { .. }))
        .collect();
    assert_eq!(
        realizes,
        [&Edge::Realizes {
            feature: FeatureId::new(key(3)),
            component: ComponentId::new(key(6)),
        }]
    );
}

#[test]
fn only_a_component_scoped_to_a_product_has_a_scoped_to_edge() {
    let conversion = convert_value(&full_export()).unwrap();
    let scoped: Vec<&Edge> = edges(&conversion)
        .iter()
        .filter(|edge| matches!(edge, Edge::ScopedTo { .. }))
        .collect();
    assert_eq!(
        scoped,
        [&Edge::ScopedTo {
            component: ComponentId::new(key(6)),
            product: ProductId::new(key(1)),
        }]
    );
}

#[test]
fn a_decision_keeps_its_keys_state_option_and_outcome() {
    let conversion = convert_value(&full_export()).unwrap();
    let decision = &conversion.document.decisions[0];
    assert_eq!(decision.id, DecisionId::new(key(20)));
    assert_eq!(decision.title, "Keys are UUIDs");
    assert_eq!(
        decision.state,
        DecisionState::Accepted {
            selected_option: OptionId::new(key(23)),
            outcome: "Version 7.".to_owned(),
        }
    );
    let options: Vec<OptionId> = decision.options.iter().map(|option| option.id).collect();
    assert_eq!(
        options,
        [OptionId::new(key(23)), OptionId::new(key(24))],
        "options in ordinal order"
    );
    let superseded = &conversion.document.decisions[1];
    assert!(matches!(
        superseded.state,
        DecisionState::Superseded { successor, .. } if successor == DecisionId::new(key(20))
    ));
}

#[test]
fn drivers_consequences_and_assessments_keep_their_fields() {
    let conversion = convert_value(&full_export()).unwrap();
    let decision = &conversion.document.decisions[0];
    assert!(matches!(
        &decision.drivers[0].payload,
        DriverPayload::Local { label, .. } if label == "D1"
    ));
    assert_eq!(
        decision.drivers[1].payload,
        DriverPayload::Subject {
            subject: RequirementId::new(key(4)).into()
        }
    );
    assert_eq!(decision.consequences[0].kind, ConsequenceKind::Obligation);
    assert_eq!(
        decision.consequences[0].subject,
        Some(RequirementId::new(key(4)).into())
    );
    assert_eq!(decision.consequences[1].subject, None);
    assert_eq!(decision.assessments.len(), 4);
    assert_eq!(decision.assessments[3].rating, Rating::Unknown);
}

#[test]
fn each_subject_link_is_a_subject_edge_with_its_role() {
    let conversion = convert_value(&full_export()).unwrap();
    let subjects: Vec<&Edge> = edges(&conversion)
        .iter()
        .filter(|edge| matches!(edge, Edge::Subject { .. }))
        .collect();
    assert_eq!(
        subjects,
        [
            &Edge::Subject {
                decision: DecisionId::new(key(20)),
                subject: RequirementId::new(key(4)).into(),
                role: SubjectRole::Outcome,
            },
            &Edge::Subject {
                decision: DecisionId::new(key(20)),
                subject: ComponentId::new(key(6)).into(),
                role: SubjectRole::Affected,
            },
        ]
    );
}

#[test]
fn every_decision_has_its_v1_external_id_as_label() {
    let conversion = convert_value(&full_export()).unwrap();
    let bindings = &conversion.document.bindings;
    assert_eq!(
        bindings.label_of(DecisionId::new(key(20))),
        Some(Label::parse("ADR-1").unwrap())
    );
    assert_eq!(
        bindings.label_of(DecisionId::new(key(30))),
        Some(Label::parse("ADR-2").unwrap())
    );
    assert_eq!(
        conversion
            .document
            .counters
            .next(loftspec::identity::LabelPrefix::Decision)
            .get(),
        3
    );
}

#[test]
fn the_derived_from_record_names_the_source_state() {
    let conversion = convert_value(&full_export()).unwrap();
    assert_eq!(
        conversion.document.derived_from,
        Some(DerivedFrom {
            authored_state_id: AuthoredStateId::new(key(99)),
            content_address: hash(91).parse::<Digest>().unwrap(),
            publish_sequence: 7,
        })
    );
}

#[test]
fn a_converted_document_hashes() {
    let conversion = convert_value(&full_export()).unwrap();
    let hashes = hash_document(&conversion.document).unwrap();
    assert_eq!(hashes.decisions.len(), 2);
}

#[test]
fn a_realization_link_whose_ends_are_not_a_feature_and_a_component_is_refused() {
    let mut value = full_export();
    value["realizationLinks"] = json!([{"featureId": uuid(4), "componentId": uuid(6)}]);
    let error = convert_value(&value).unwrap_err();
    assert!(matches!(error, ConvertError::Link { .. }), "{error}");
}

/// The `full_export()` with ADR-1's outcome subject and its subject driver naming nodes the
/// export no longer holds, last labeled RQ-9 and RQ-8.
fn with_deleted_subjects() -> serde_json::Value {
    let mut value = full_export();
    let decision = &mut value["architectureDecisions"][0];
    let link = &mut decision["subjectLinks"][0]["subject"];
    link["nodeId"] = json!(uuid(77));
    link["externalId"] = json!("RQ-9");
    let driver = &mut decision["elements"][4]["payload"]["value"]["subject"];
    driver["nodeId"] = json!(uuid(78));
    driver["externalId"] = json!("RQ-8");
    value
}

fn former(text: &str) -> NodeRef {
    NodeRef::Former(Label::parse(text).unwrap())
}

#[test]
fn a_reference_to_a_node_the_export_does_not_hold_is_its_former_label() {
    let conversion = convert_value(&with_deleted_subjects()).unwrap();
    assert!(edges(&conversion).contains(&Edge::Subject {
        decision: DecisionId::new(key(20)),
        subject: former("RQ-9"),
        role: SubjectRole::Outcome,
    }));
    assert_eq!(
        conversion.document.decisions[0].drivers[1].payload,
        DriverPayload::Subject {
            subject: former("RQ-8")
        }
    );
}

#[test]
fn a_former_label_enters_the_edges_root_and_the_decision_view_as_an_object() {
    let conversion = convert_value(&with_deleted_subjects()).unwrap();
    let (_, views) = hash_indexed_with_views(&Indexed::of(&conversion.document).unwrap());
    let (_, _, edges_view) = views
        .roots
        .iter()
        .find(|(name, _, _)| *name == "edges")
        .unwrap();
    assert!(edges_view.to_string().contains(r#"{"formerLabel":"RQ-9"}"#));
    let decision_view = &views.decisions[&DecisionId::new(key(20))];
    assert!(
        decision_view
            .to_string()
            .contains(r#"{"formerLabel":"RQ-8"}"#)
    );
}

#[test]
fn a_subject_of_no_kind_the_format_holds_is_refused() {
    let mut value = full_export();
    value["architectureDecisions"][0]["subjectLinks"][0]["subject"]["type"] = json!("FacetTag");
    value["architectureDecisions"][0]["subjectLinks"][0]["subject"]["tier"] = json!(null);
    value["architectureDecisions"][0]["subjectLinks"][0]["subject"]["nodeId"] = json!(uuid(77));
    let error = convert_value(&value).unwrap_err();
    assert!(error.to_string().contains("ADR-1"), "{error}");
}

#[test]
fn a_resolvable_reference_in_a_name_or_body_is_a_mentions_edge() {
    let mut value = full_export();
    value["nodes"][3]["body"] = json!("Builds on RQ-2, D-2/F-1 and RQ-2 again; see ADR-1.");
    let conversion = convert_value(&value).unwrap();
    let mentions: Vec<&Edge> = edges(&conversion)
        .iter()
        .filter(|edge| matches!(edge, Edge::Mentions { .. }))
        .collect();
    let source = ElementId::from(RequirementId::new(key(4)));
    assert_eq!(
        mentions,
        [
            &Edge::Mentions {
                source,
                target: ElementId::from(RequirementId::new(key(13))),
            },
            &Edge::Mentions {
                source,
                target: ElementId::from(FeatureId::new(key(3))),
            },
            &Edge::Mentions {
                source,
                target: ElementId::from(DecisionId::new(key(20))),
            },
        ]
    );
}

#[test]
fn a_reference_that_does_not_resolve_is_a_finding() {
    let mut value = full_export();
    // RQ-5 is the highest Requirement label, so RQ-4 was allocated once and has since gone.
    for node in value["nodes"].as_array_mut().unwrap() {
        if node["nodeId"] == uuid(13) {
            node["externalId"] = json!("RQ-5");
        }
    }
    value["nodes"][4]["name"] = json!("Every node record carries the key RQ-4 names.");
    let conversion = convert_value(&value).unwrap();
    assert!(conversion.findings.contains(&Finding::UnresolvedReference {
        node: NodeId::Criterion(CriterionId::new(key(5))),
        reference: Label::parse("RQ-4").unwrap(),
    }));
}

#[test]
fn a_label_above_every_label_of_its_prefix_is_not_a_reference() {
    let mut value = full_export();
    value["nodes"][4]["name"] = json!("A client assertion accepts ES256 with P-256.");
    let conversion = convert_value(&value).unwrap();
    assert!(
        !conversion
            .findings
            .iter()
            .any(|finding| matches!(finding, Finding::UnresolvedReference { .. })),
        "{:?}",
        conversion.findings
    );
}

#[test]
fn a_body_is_kept_byte_for_byte_and_a_heading_in_it_is_a_finding() {
    let body = "Keys.\n\n## Rationale\n\tTabbed, trailing space. \n";
    let mut value = full_export();
    value["nodes"][2]["body"] = json!(body);
    let conversion = convert_value(&value).unwrap();
    let feature = &conversion.document.products[0].feature_groups[0].features[0];
    assert_eq!(feature.details.body.as_deref(), Some(body));
    assert!(conversion.findings.contains(&Finding::HeadingInBody {
        node: NodeId::Feature(FeatureId::new(key(3))),
        line: 3,
    }));
}

#[test]
fn conversion_distinguishes_a_break_after_a_list_from_a_nested_heading() {
    assert_only_heading(
        "- item\n---\n\n> First\n> Last\n> ---\n#\x0cText\n#\x0bText",
        5,
    );
}

#[test]
fn conversion_reports_only_the_heading_after_nested_fences() {
    assert_only_heading(NESTED_FENCES, 11);
}

fn assert_only_heading(body: &str, line: usize) {
    let mut value = full_export();
    value["nodes"][2]["body"] = json!(body);
    let conversion = convert_value(&value).unwrap();
    let feature = &conversion.document.products[0].feature_groups[0].features[0];
    assert_eq!(feature.details.body.as_deref(), Some(body));
    let headings: Vec<_> = conversion
        .findings
        .into_iter()
        .filter(|finding| matches!(finding, Finding::HeadingInBody { .. }))
        .collect();
    assert_eq!(
        headings,
        [Finding::HeadingInBody {
            node: NodeId::Feature(FeatureId::new(key(3))),
            line,
        }]
    );
}

/// The full export with each listed Component's v1 scope replaced.
fn scoped(mut export: serde_json::Value, scopes: &[(u32, serde_json::Value)]) -> serde_json::Value {
    for node in export["nodes"].as_array_mut().unwrap() {
        if let Some((_, scope)) = scopes.iter().find(|(n, _)| node["nodeId"] == uuid(*n)) {
            node["componentScope"] = scope.clone();
        }
    }
    export
}

fn boundary_of(conversion: &Conversion, n: u32) -> Option<Boundary> {
    let mut found = None;
    conversion.document.walk(&mut |node| {
        if let loftspec::model::node::Node::Component(component) = node
            && component.id == Some(ComponentId::new(key(n)))
        {
            found = Some(component.boundary);
        }
    });
    found.expect("the Component is converted")
}

#[test]
fn a_component_the_export_scopes_as_external_has_the_boundary_external() {
    let export = scoped(full_export(), &[(6, json!({"kind": "external"}))]);
    let conversion = convert_value(&export).unwrap();
    assert_eq!(boundary_of(&conversion, 6), Some(Boundary::External));
    assert_eq!(
        boundary_of(&conversion, 10),
        None,
        "the nested Component takes it on"
    );
}

#[test]
fn a_component_scoped_to_a_product_or_the_document_has_no_boundary() {
    let conversion = convert_value(&full_export()).unwrap();
    assert_eq!(boundary_of(&conversion, 6), None);
    let export = scoped(full_export(), &[(6, json!({"kind": "document"}))]);
    assert_eq!(boundary_of(&convert_value(&export).unwrap(), 6), None);
}

#[test]
fn a_component_scoped_internally_beneath_an_external_one_is_a_finding() {
    let export = scoped(
        full_export(),
        &[
            (6, json!({"kind": "external"})),
            (10, json!({"kind": "document"})),
        ],
    );
    let conversion = convert_value(&export).unwrap();
    assert!(
        conversion
            .findings
            .contains(&Finding::InternalUnderExternal {
                component: ComponentId::new(key(10)),
                ancestor: ComponentId::new(key(6)),
            })
    );
    assert_eq!(boundary_of(&conversion, 10), None);
}

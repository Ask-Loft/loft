//! The Quality Attribute a monitoring binding names (`V2-015`): it takes one where it is the
//! document's own, is monitored and is not aggregated as `single`, and the finding gives each
//! reason why it takes none.

use loftspec::base::content::attributes::{QualityAggregation, VerificationFate};
use loftspec::inspect::lint::{RuleId, Severity};
use loftspec::model::document::Document;
use loftspec::model::tree::QualityAttribute;

use super::{APPLIES, LATENCY, applies_with, document, found, latency, reported};
use crate::common::check::lint::severity;
use crate::common::copies::{self, HANDLE, copy_at, requiring};
use crate::common::merge::with;

/// Asserts that a `page_latency` naming the Quality Attribute `key`, by its last digits, raises
/// over `document` one finding, at the key, that says `message`.
#[track_caller]
fn refused(document: &Document, key: &str, message: &str) {
    let named = format!("qualityAttribute: ^00000000-0000-7000-8000-{key:0>12}");
    let marked = applies_with(LATENCY, &named);
    reported(document, &marked, &[(RuleId::V2015, message)]);
}

/// Asserts that a `page_latency` of the Quality Attribute that `change` makes raises one finding,
/// at the key, that gives `reasons`.
#[track_caller]
fn takes_none(change: impl FnOnce(&mut QualityAttribute), reasons: &str) {
    let message = format!("The Quality Attribute takes no monitoring binding: {reasons}.");
    refused(&latency(change), "8", &message);
}

#[test]
fn a_binding_that_gives_a_key_of_no_node_is_reported_at_the_key() {
    let message = "No Quality Attribute of the document has this key.";
    refused(&document(), "3e7", message);
}

#[test]
fn a_binding_that_gives_the_key_of_another_kind_of_node_is_told_the_kind() {
    let message = "The node with this key is of the kind `requirement`, not a Quality Attribute.";
    refused(&document(), "4", message);
}

#[test]
fn a_binding_to_a_quality_attribute_in_a_copy_of_another_documents_interface_is_reported() {
    let mut document = document();
    let mut owner = copies::owner();
    let mut attribute = document.components[0].component.quality_attributes[0].clone();
    attribute.id = Some(loftspec::ids::QualityAttributeId::new(crate::common::key(
        0x2a,
    )));
    owner.interfaces[0].quality_attributes = vec![attribute];
    let other = requiring();
    document.connected = other.connected;
    document.remote = other.remote;
    document.documents = other.documents;
    document.copies = vec![copy_at(&owner, HANDLE, 3)];
    let message = "The node with this key is of another document, `format`; a monitoring \
                   binding reads a Quality Attribute of its own document.";
    refused(&document, "2a", message);
}

#[test]
fn a_binding_to_a_quality_attribute_that_is_not_monitored_is_reported_with_its_fate() {
    takes_none(
        |attribute| attribute.verification_fate = Some(VerificationFate::Proved),
        "its `verificationFate` is `proved`, not `monitored`",
    );
    takes_none(
        |attribute| attribute.verification_fate = Some(VerificationFate::Sampled),
        "its `verificationFate` is `sampled`, not `monitored`",
    );
    takes_none(
        |attribute| attribute.verification_fate = None,
        "its `verificationFate` is left out, not `monitored`",
    );
}

#[test]
fn a_binding_to_a_quality_attribute_aggregated_as_single_is_reported() {
    takes_none(
        |attribute| attribute.target.aggregation = QualityAggregation::Single,
        "its aggregation is `single`",
    );
}

#[test]
fn a_quality_attribute_that_takes_none_for_two_reasons_raises_one_finding_that_gives_both() {
    takes_none(
        |attribute| {
            attribute.verification_fate = Some(VerificationFate::Sampled);
            attribute.target.aggregation = QualityAggregation::Single;
        },
        "its `verificationFate` is `sampled`, not `monitored`, and its aggregation is `single`",
    );
}

#[test]
fn a_binding_to_a_quality_attribute_that_is_not_monitored_is_judged_by_its_target_all_the_same() {
    let proved = latency(|attribute| attribute.verification_fate = Some(VerificationFate::Proved));
    let named = "qualityAttribute: ^00000000-0000-7000-8000-000000000008";
    let edits = [(LATENCY, named), ("reading: p95", "reading: ^mean")];
    let refused = "The Quality Attribute takes no monitoring binding: its `verificationFate` is \
                   `proved`, not `monitored`.";
    let reading = "The aggregation `p95` takes the reading `p95`, not `mean`.";
    let expected = [(RuleId::V2015, refused), (RuleId::V2017, reading)];
    reported(&proved, &with(APPLIES, &edits), &expected);
}

#[test]
fn a_monitored_quality_attribute_that_no_binding_reads_raises_no_finding() {
    let (declared, _) = APPLIES.split_once("bindings:\n").unwrap();
    assert_eq!(found(&document(), declared), []);
}

#[test]
fn a_binding_to_a_quality_attribute_that_takes_none_is_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2015), Severity::Warning);
}

//! Departed bindings (Labels and aliases): the binding of a key that left the document stays in
//! the bindings file marked departed, keeps every label it held, resolves to nothing and enters
//! no root, as the state its last publish recorded does not.

use crate::common::full::full_document;
use crate::common::{key, label, proposed_decision, small_document};
use loftspec::canonical::Digest;
use loftspec::change::publish::allocate;
use loftspec::codec;
use loftspec::ids::{DecisionId, RequirementId};
use loftspec::model::bindings::LabelChange;
use loftspec::model::bindings::{BindingError, Bindings};
use loftspec::model::decision::StateKind;
use loftspec::model::hash::hash_document;
use loftspec::model::validate::{ValidationError, validate};

#[test]
fn a_departed_binding_enters_no_root() {
    let plain = small_document();
    let mut departed = plain.clone();
    let gone = DecisionId::new(key(90));
    departed.bindings.bind(gone, label("ADR-5")).unwrap();
    departed.bindings.change(gone, LabelChange::Depart).unwrap();
    let roots = |document| hash_document(document).unwrap().roots;
    assert_eq!(roots(&departed), roots(&plain));
}

#[test]
fn a_bindings_published_state_and_history_enter_no_root() {
    let plain = small_document();
    let mut recorded = plain.clone();
    let history = "ab".repeat(32).parse::<Digest>().unwrap();
    let decision = DecisionId::new(key(20));
    recorded
        .bindings
        .change(
            decision,
            LabelChange::Published {
                state: Some(StateKind::Accepted),
                history: Some(history),
            },
        )
        .unwrap();
    let roots = |document| hash_document(document).unwrap().roots;
    assert_eq!(roots(&recorded), roots(&plain));
}

#[test]
fn a_departed_label_resolves_to_no_element() {
    let document = full_document();
    assert_eq!(document.bindings.resolve(label("ADR-5")), None);
    assert_eq!(document.bindings.resolve(label("ADR-4")), None);
    assert_eq!(
        document.bindings.resolve(label("RQ-2")),
        Some(RequirementId::new(key(4)).into())
    );
}

#[test]
fn a_departed_label_names_its_element_as_a_former_label_and_a_live_one_does_not() {
    let document = full_document();
    assert_eq!(
        document.bindings.former(label("ADR-5")),
        Some(DecisionId::new(key(90)).into())
    );
    assert_eq!(document.bindings.former(label("RQ-2")), None);
    assert_eq!(document.bindings.former(label("RQ-999")), None);
}

#[test]
fn a_departed_binding_reads_back_with_its_labels_and_its_record() {
    let document = codec::read(&codec::write(&full_document())).unwrap();
    let binding = document
        .bindings
        .iter()
        .find(|binding| binding.element.key() == key(90))
        .unwrap();
    assert!(binding.departed);
    assert_eq!(binding.element, DecisionId::new(key(90)).into());
    assert_eq!(binding.label, label("ADR-5"));
    assert_eq!(binding.aliases, [label("ADR-4")]);
    assert_eq!(binding.withdrawn, [label("ADR-3")]);
    assert_eq!(binding.published_state, Some(StateKind::Accepted));
    assert_eq!(
        binding.published_history,
        Some("cd".repeat(32).parse::<Digest>().unwrap())
    );
}

#[test]
fn a_departed_label_is_never_allocated_to_another_key() {
    let mut document = small_document();
    let gone = DecisionId::new(key(90));
    document.bindings.bind(gone, label("ADR-5")).unwrap();
    document.bindings.change(gone, LabelChange::Depart).unwrap();
    document
        .decisions
        .push(proposed_decision(key(91), "a-new-proposal"));
    let allocated = allocate(&mut document);
    let given = allocated
        .iter()
        .find(|given| given.element == DecisionId::new(key(91)).into());
    assert_eq!(given.map(|given| given.label), Some(label("ADR-6")));
    assert_eq!(document.bindings.label_of(gone), None);
}

/// Bindings in which the departed key 90 left with `RQ-5`, and the Requirement holds `RQ-1`
/// live and `RQ-2` as an alias.
fn departed_with(departed: &str) -> Bindings {
    let mut bindings = Bindings::default();
    let gone = RequirementId::new(key(90));
    bindings.bind(gone, label(departed)).unwrap();
    bindings.change(gone, LabelChange::Depart).unwrap();
    bindings
        .bind(RequirementId::new(key(4)), label("RQ-2"))
        .unwrap();
    bindings
        .change(
            RequirementId::new(key(4)),
            LabelChange::Relabel(label("RQ-1")),
        )
        .unwrap();
    bindings
}

#[test]
fn a_departed_label_that_another_key_holds_is_an_error_naming_both_keys_and_the_label() {
    for held in ["RQ-1", "RQ-2"] {
        let expected = BindingError::DepartedLabelHeld {
            label: label(held),
            departed: RequirementId::new(key(90)).into(),
            holder: RequirementId::new(key(4)).into(),
        };
        assert_eq!(
            departed_with(held).validate(),
            std::slice::from_ref(&expected),
            "{held}"
        );
        let message = expected.to_string();
        for named in [held.to_owned(), key(90).to_string(), key(4).to_string()] {
            assert!(message.contains(&named), "{message}");
        }
    }
}

#[test]
fn a_departed_label_that_no_other_key_carries_is_no_error() {
    assert_eq!(departed_with("RQ-5").validate(), Vec::new());
    let document = full_document();
    let errors = validate(&document);
    assert!(
        !errors
            .iter()
            .any(|error| matches!(error, ValidationError::Binding(_))),
        "{errors:?}"
    );
}

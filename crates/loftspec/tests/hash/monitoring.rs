//! The monitoring declaration in the state view (The monitoring declaration): the digest of the
//! text of `spec/berth.yaml` enters it under every state view.

use loftspec::canonical::{Digest, Domain, digest};
use loftspec::model::document::{Companions, Document};
use loftspec::model::hash::{
    StateView, hash_document, lint_digest, monitoring_digest, state_root, state_view,
};
use serde_json::{Value, json};

use super::foreign::crossing;
use super::state_view::extended;
use crate::common::small_document;

const DECLARATION: &str = "sources:\n  - name: shelf\nevents:\n  - name: search\n";
const LINT: &str = "rules: []\n";
const VIEWS: [StateView; 2] = [StateView::One, StateView::Two];

/// The state root under `view` of the small document in a tree whose declaration is
/// `monitoring`.
fn root_with(view: StateView, monitoring: Option<&str>) -> Digest {
    let document = small_document();
    let roots = hash_document(&document).unwrap().roots;
    let companions = Companions {
        lint: Some(LINT),
        monitoring,
    };
    state_root(&document, &roots, view, companions)
}

/// The state view under `view` of `document` in a tree that holds the declaration and, where it
/// is given, the lint configuration `lint`, spelled out member by member.
fn spelled_out(document: &Document, view: StateView, lint: Option<&str>) -> Value {
    let roots = hash_document(document).unwrap().roots;
    let mut members = vec![
        json!("loftspec/1"),
        json!("sha256-jcs/1"),
        json!(document.id),
        json!(roots.content),
        json!(roots.bindings),
        Value::Null,
    ];
    members.extend(roots.extensions.map(|root| json!(root)));
    members.push(json!({ "monitoringDeclaration": monitoring_digest(DECLARATION) }));
    if view == StateView::Two {
        members.extend(lint.map(|lint| json!({ "lintConfiguration": lint_digest(lint) })));
    }
    members.extend(roots.pins.map(|pins| json!({ "pins": pins })));
    Value::Array(members)
}

#[test]
fn a_declarations_digest_stands_after_the_extensions_root_and_before_the_lint_and_pins_digests() {
    let mut both = crossing();
    both.products.clone_from(&extended().products);
    for (document, extensions, pins) in [
        (small_document(), false, false),
        (extended(), true, false),
        (crossing(), false, true),
        (both, true, true),
    ] {
        let roots = hash_document(&document).unwrap().roots;
        assert_eq!(roots.extensions.is_some(), extensions);
        assert_eq!(roots.pins.is_some(), pins);
        for view in VIEWS {
            for lint in [None, Some(LINT)] {
                let companions = Companions {
                    lint,
                    monitoring: Some(DECLARATION),
                };
                assert_eq!(
                    state_view(&document, &roots, view, companions),
                    spelled_out(&document, view, lint),
                    "{view:?} {lint:?}"
                );
            }
        }
    }
}

#[test]
fn a_declarations_digest_is_over_its_whole_text_as_one_json_string() {
    assert_eq!(
        monitoring_digest(DECLARATION),
        digest(Domain::Monitoring, &json!(DECLARATION))
    );
    assert_eq!(
        Domain::Monitoring.as_str(),
        "loftspec/monitoring-declaration/1"
    );
}

#[test]
fn a_tree_without_a_declaration_keeps_the_state_root_its_document_had() {
    for document in [small_document(), extended(), crossing()] {
        let roots = hash_document(&document).unwrap().roots;
        for view in VIEWS {
            let without = state_root(&document, &roots, view, Companions::default());
            assert_eq!(without, roots.state, "{view:?}");
        }
    }
}

#[test]
fn any_change_of_a_declaration_changes_the_state_root_under_both_state_views() {
    let relaid = format!("{DECLARATION}\n");
    for view in VIEWS {
        let with = root_with(view, Some(DECLARATION));
        assert_ne!(with, root_with(view, None), "adding or removing the file");
        assert_ne!(with, root_with(view, Some(&relaid)), "an empty line more");
    }
}

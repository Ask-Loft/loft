//! Replacing a node's own content in place (Library entry points): its name, words and other
//! fields change, while the nodes beneath it and its place stay as they are.

use loftspec::change::edit::{self, OwnedNode, Refusal};
use loftspec::ids::{FeatureId, NodeId};
use loftspec::kind::NodeKind;
use loftspec::model::node::Node;
use loftspec::model::tree::Details;

use crate::common::editing::{
    KEYS, LABELS, ROOT, SLUGS, beneath, changes, editable, features, found_node,
};
use crate::common::{feature, key};

/// The node `n` finds in the editable document, owned.
fn owned(n: u32) -> OwnedNode {
    OwnedNode::from(found_node(&editable(), n))
}

#[test]
fn a_node_alone_holds_its_own_content_and_no_node_beneath_it() {
    let keys = owned(KEYS);
    assert!(!beneath(keys.node()).is_empty() && beneath(keys.node()).len() > 1);
    let alone = keys.alone();
    assert_eq!(beneath(alone.node()), [KEYS]);
    assert_eq!(alone.node().name(), "Keys");
    let Node::Feature(feature) = alone.node() else {
        panic!("a Feature");
    };
    assert!(feature.details.sections.is_empty() && feature.requirements.is_empty());
}

#[test]
fn a_replaced_node_takes_the_new_content_and_keeps_its_place_and_every_node_beneath_it() {
    let before = editable();
    let mut document = before.clone();
    let Node::Feature(keys) = found_node(&before, KEYS) else {
        panic!("a Feature");
    };
    let mut renamed = keys.clone();
    renamed.name = "Keys and handles".to_owned();
    renamed.details = Details::with_body("Every node carries a key.");
    renamed.requirements.clear();
    edit::replace(&mut document, renamed.into()).unwrap();
    let after = found_node(&document, KEYS);
    assert_eq!(after.name(), "Keys and handles");
    assert_eq!(beneath(after), beneath(found_node(&before, KEYS)));
    assert_eq!(features(&document, 0), [KEYS, LABELS, SLUGS]);
    let changes = changes(&before, &document);
    assert_eq!(changes.changed, [KEYS]);
    assert!(changes.added.is_empty() && changes.removed.is_empty() && changes.moved.is_empty());
}

#[test]
fn a_root_component_replaced_by_a_component_keeps_its_slug() {
    let before = editable();
    let mut document = before.clone();
    let Node::Component(root) = found_node(&before, ROOT) else {
        panic!("a Component");
    };
    let mut renamed = root.clone();
    renamed.name = "Store".to_owned();
    edit::replace(&mut document, renamed.into()).unwrap();
    assert_eq!(document.components[0].slug, before.components[0].slug);
    assert_eq!(found_node(&document, ROOT).name(), "Store");
    assert_eq!(changes(&before, &document).changed, [ROOT]);
}

#[test]
fn replacing_a_node_the_document_does_not_hold_or_one_without_a_key_is_refused() {
    let before = editable();
    let mut document = before.clone();
    let unheld = feature(key(0x1ff), "Unheld", Vec::new());
    let refused = edit::replace(&mut document, unheld.into());
    let id: NodeId = FeatureId::new(key(0x1ff)).into();
    assert_eq!(refused, Err(Refusal::UnknownNode(id)));
    let mut keyless = feature(key(0x1fe), "Keyless", Vec::new());
    keyless.id = None;
    let refused = edit::replace(&mut document, keyless.into());
    assert_eq!(refused, Err(Refusal::Keyless(NodeKind::Feature)));
    assert_eq!(document, before);
}

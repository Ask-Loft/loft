//! The spec nodes an Assembly's tasks and decisions name, with what the page needs to place each
//! (the Feature "Follow a criterion to the task that builds it"): the nodes above it, and the
//! criteria of each Requirement named.

use std::collections::BTreeSet;

use loftspec::identity::Key;
use loftspec::kind::NodeKind;
use loftspec::model::document::Document;
use serde_json::{Value, json};

use super::Walked;

/// Each node of `document` whose key is one of `keys`, each node above one of them and each
/// criterion of a Requirement among them, in the document's order, then each decision whose key
/// is one of `keys`: each with its key, kind, label and name and, where one lies above it, that
/// node's key.
pub fn around(document: &Document, keys: &BTreeSet<Key>) -> Vec<Value> {
    let walked = Walked::of(document);
    let mut wanted: BTreeSet<Key> = BTreeSet::new();
    for (key, entry) in &walked.entries {
        let under_named = entry.kind == NodeKind::Criterion
            && entry.parent.is_some_and(|parent| keys.contains(&parent));
        if !keys.contains(key) && !under_named {
            continue;
        }
        let mut at = Some(*key);
        while let Some(key) = at.filter(|key| wanted.insert(*key)) {
            at = walked.entries.get(&key).and_then(|entry| entry.parent);
        }
    }
    let nodes = walked.order.iter().filter(|key| wanted.contains(key));
    let nodes = nodes.filter_map(|key| {
        let entry = walked.entries.get(key)?;
        Some(json!({
            "key": key.to_string(),
            "kind": entry.kind.as_str(),
            "label": entry.label,
            "name": entry.name,
            "parent": entry.parent.map(|parent| parent.to_string()),
        }))
    });
    let decisions = document.decisions.iter();
    let decisions = decisions.filter(|decision| keys.contains(&decision.id.key()));
    let decisions = decisions.map(|decision| {
        let label = document.bindings.label_of(decision.id);
        json!({
            "key": decision.id.key().to_string(),
            "kind": "decision",
            "label": label.map(|label| label.to_string()),
            "name": decision.title,
            "parent": null,
        })
    });
    nodes.chain(decisions).collect()
}

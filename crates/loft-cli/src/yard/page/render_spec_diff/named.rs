//! The spec nodes an Assembly's Yard Log names, as a read names them: a node the tree holds as
//! the tree names it, and one its spec diff removed as the base revision named it.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;
use yardlog::{Key, YardLog};

use crate::yard::page::views;

/// Each node and decision whose key is one of `keys` that the specification under `tree` holds,
/// with its key, its kind, its label and its name, in the order of their keys, then each that the
/// spec diff of `log` removes; none where the tree holds no specification that reads and the spec
/// diff removes none.
pub fn named(log: &YardLog, tree: &Path, keys: &BTreeSet<Key>) -> Option<Value> {
    let held = views::named(tree, keys);
    with_removed(log, keys, held)
}

/// [`named`], with each node above one of them and the criteria of each Requirement among them,
/// as the page places them.
pub fn around(log: &YardLog, tree: &Path, keys: &BTreeSet<Key>) -> Option<Value> {
    let held = views::around(tree, keys);
    with_removed(log, keys, held)
}

/// `held`, the nodes a tree holds, then each node of `keys` that it lacks and that the spec diff
/// of `log` removes.
fn with_removed(log: &YardLog, keys: &BTreeSet<Key>, held: Option<Value>) -> Option<Value> {
    let reads = held.is_some();
    let mut nodes = match held {
        Some(Value::Array(nodes)) => nodes,
        _ => Vec::new(),
    };
    let wanted: BTreeSet<String> = keys.iter().map(Key::to_string).collect();
    let is_wanted = |node: &Value, nodes: &[Value]| {
        node["key"].as_str().is_some_and(|key| wanted.contains(key))
            && !nodes.iter().any(|held| held["key"] == node["key"])
    };
    let spec_diff = super::nodes(log).unwrap_or_default();
    for node in spec_diff["removed"].as_array().into_iter().flatten() {
        if is_wanted(node, &nodes) {
            nodes.push(node.clone());
        }
    }
    (reads || !nodes.is_empty()).then_some(Value::Array(nodes))
}

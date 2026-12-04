//! The spec nodes a batch names: each node a task serves or a decision bears on is one the
//! tree's specification holds. Only the tree knows its nodes, so the check reads it before Yard
//! Log's lock is taken, as the views do.

use std::collections::BTreeSet;
use std::path::Path;

use yardlog::Key;
use yardlog::input::{Fault, Input, Request};

use crate::yard::page::views;

/// The field of `input` that names spec nodes, and the keys it names.
fn named(input: &Input) -> Option<(&'static str, &[Key])> {
    match &input.request {
        Request::Task { task, .. } => Some(("serves", &task.serves)),
        Request::Decision { bears_on, .. } => Some(("bearsOn", bears_on)),
        _ => None,
    }
}

/// A fault for each node `inputs` name that the specification under `tree` does not hold,
/// naming its key; every node named is unknown where the tree holds no specification that
/// reads.
pub fn unknown(tree: &Path, inputs: &[Input]) -> Vec<Fault> {
    let keys: BTreeSet<Key> = (inputs.iter().filter_map(named))
        .flat_map(|(_, keys)| keys.iter().copied())
        .collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let held = views::named(tree, &keys).unwrap_or_default();
    let held: BTreeSet<&str> = (held.as_array().into_iter().flatten())
        .filter_map(|node| node["key"].as_str())
        .collect();
    let mut faults = Vec::new();
    for input in inputs {
        let Some((field, keys)) = named(input) else {
            continue;
        };
        for key in keys {
            if !held.contains(key.to_string().as_str()) {
                faults.push(Fault {
                    block: input.id.to_string(),
                    field: field.to_owned(),
                    message: format!(
                        "names `{key}`, which the tree's specification does not hold; name a \
                         node or a decision by its key, as `loft find` prints it"
                    ),
                });
            }
        }
    }
    faults
}

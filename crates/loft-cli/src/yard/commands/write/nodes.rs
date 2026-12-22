//! The spec nodes a batch names: each node a task serves is one the tree's specification holds,
//! and each node a decision bears on or a spec diff's answer names is one that it or the base
//! revision's holds, since a change removes nodes. Only the tree and git know them, so the check
//! reads them before Yard Log's lock is taken, as the views do.

use std::collections::BTreeSet;
use std::path::Path;

use yardlog::Key;
use yardlog::input::{Fault, Input, Request};
use yardlog_store::Held;

use crate::yard::branch::log_of;
use crate::yard::page::views;

/// The nodes one block names.
struct Named<'a> {
    input: &'a Input,
    field: &'static str,
    keys: Vec<Key>,
    /// Whether it may name a node the change removed.
    may_be_removed: bool,
}

impl<'a> Named<'a> {
    fn of(input: &'a Input) -> Option<Self> {
        let (field, keys, may_be_removed) = match &input.request {
            Request::Task { task, .. } => ("serves", task.serves.clone(), false),
            Request::Decision { bears_on, .. } => ("bearsOn", bears_on.clone(), true),
            Request::Approval(approval) => {
                let answers = approval.answer.answers.iter().flatten();
                let keys = answers.flat_map(|met| met.met_by.clone()).collect();
                ("answers", keys, true)
            }
            _ => return None,
        };
        Some(Self {
            input,
            field,
            keys,
            may_be_removed,
        })
    }

    fn keys(&self) -> impl Iterator<Item = Key> {
        self.keys.iter().copied()
    }

    /// A fault for each node it names that is not one of `known`.
    fn faults(&self, known: &BTreeSet<Key>) -> Vec<Fault> {
        let lacking = if self.may_be_removed {
            "which neither the tree's specification nor the base revision's holds"
        } else {
            "which the tree's specification does not hold"
        };
        (self.keys.iter())
            .filter(|key| !known.contains(key))
            .map(|key| Fault {
                block: self.input.id.to_string(),
                field: self.field.to_owned(),
                message: format!(
                    "names `{key}`, {lacking}; name a node or a decision by its key, as \
                     `loft find` prints it"
                ),
            })
            .collect()
    }
}

/// A fault for each node `inputs` name that no specification they may name it from holds, naming
/// its key: the one under `tree`, or the one the branch of the Yard Log `held` left its base
/// with. Every node named is unknown where neither reads.
pub fn unknown(tree: &Path, held: &Held, inputs: &[Input]) -> Vec<Fault> {
    let named: Vec<Named<'_>> = inputs.iter().filter_map(Named::of).collect();
    let all: BTreeSet<Key> = (named.iter()).flat_map(Named::keys).collect();
    if all.is_empty() {
        return Vec::new();
    }
    let present = views::named(tree, &all).unwrap_or_default();
    let present: BTreeSet<Key> = (present.as_array().into_iter().flatten())
        .filter_map(|node| Key::parse(node["key"].as_str()?).ok())
        .collect();
    let absent: BTreeSet<Key> = (named.iter())
        .filter(|named| named.may_be_removed)
        .flat_map(Named::keys)
        .filter(|key| !present.contains(key))
        .collect();
    let mut with_removed = present.clone();
    if let Some(log) = log_of(held).filter(|_| !absent.is_empty()) {
        with_removed.extend(views::held_at(tree, &log.root.base, &absent));
    }
    (named.iter())
        .flat_map(|named| {
            named.faults(if named.may_be_removed {
                &with_removed
            } else {
                &present
            })
        })
        .collect()
}

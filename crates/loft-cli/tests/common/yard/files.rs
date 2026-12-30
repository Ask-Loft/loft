//! A repository whose tree differs from its base in the files beside the document alone,
//! `spec/lint.yaml` and `spec/berth.yaml`, which no node or decision tells of.

use std::fs;

use serde_json::{Value, json};

use super::Yard;
use crate::common::base::COMPANIONS;

/// What a report lists of the files that [`change`] leaves apart from the base.
pub fn changed() -> Value {
    json!([
        { "path": "spec/lint.yaml", "change": "changed" },
        { "path": "spec/berth.yaml", "change": "added" },
    ])
}

/// [`Yard::with_spec`], whose tree and base hold `spec/lint.yaml` and no `spec/berth.yaml`.
pub fn with_a_lint_configuration() -> Yard {
    let mut yard = Yard::with_spec();
    let (lint, text, _) = COMPANIONS[0];
    fs::write(yard.scratch.file(lint), text).unwrap();
    yard.rebased();
    yard
}

/// Changes `spec/lint.yaml` and adds `spec/berth.yaml` in the tree of `yard`, made by
/// [`with_a_lint_configuration`].
pub fn change(yard: &Yard) {
    let (lint, _, other) = COMPANIONS[0];
    fs::write(yard.scratch.file(lint), other).unwrap();
    declare(yard);
}

/// Adds `spec/berth.yaml` to the tree of `yard`.
pub fn declare(yard: &Yard) {
    let (monitoring, declared, _) = COMPANIONS[1];
    fs::write(yard.scratch.file(monitoring), declared).unwrap();
}

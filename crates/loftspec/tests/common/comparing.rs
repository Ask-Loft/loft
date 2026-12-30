//! Two versions of a document compared, each a document and nothing beside it.

use loftspec::compare::diff::{Comparison, Version, compare};
use loftspec::model::document::{Companions, Document};

/// A version that holds neither a lint configuration nor a monitoring declaration.
pub fn version(document: &Document) -> Version<'_> {
    Version {
        document,
        companions: Companions::default(),
    }
}

/// The comparison of `older` with `newer`, neither holding a file beside its document.
pub fn compared(older: &Document, newer: &Document) -> Comparison {
    compare(version(older), version(newer)).unwrap()
}

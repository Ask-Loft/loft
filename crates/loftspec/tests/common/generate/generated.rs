//! Generated documents: the full document with one of its files edited at random, as the merge
//! properties edit it, then formatted and read; or a rich document edited at random in memory.
//! Each reads, so the properties that hold of a read document hold of each.

use std::collections::BTreeMap;

use loftspec::base::content::ext::ExtValue;
use loftspec::base::names::Namespace;
use loftspec::codec;
use loftspec::ids::RequirementId;
use loftspec::model::bindings::LabelChange;
use loftspec::model::document::Document;
use loftspec::paths::SpecPath;
use proptest::prelude::*;

use crate::common::full::full_nested_document;
use crate::common::generate::doc_edits::{doc_edit, doc_edited};
use crate::common::generate::edits::{Side, edit, edited, growth};
use crate::common::generate::merge_cases::{FIXTURES, fixture_files};
use crate::common::{key, label, term};

/// The full nested document with a term list, `ext` on its Feature and a departed binding.
pub fn rich_document() -> Document {
    let mut document = full_nested_document();
    document.terms = vec![term(70, "record", &["row", "entry"])];
    let feature = &mut document.products[0].feature_groups[0].features[0];
    feature.details.ext =
        BTreeMap::from([(Namespace::parse("tool").unwrap(), ExtValue::Integer(3))]);
    let departed = RequirementId::new(key(99));
    document.bindings.bind(departed, label("RQ-40")).unwrap();
    document
        .bindings
        .change(departed, LabelChange::Depart)
        .unwrap();
    document
}

/// The full document with the file of fixture `file` grown and edited, formatted, and read;
/// none where it does not read.
fn file_edited(
    file: usize,
    grown: &[crate::common::generate::edits::Edit],
    edits: &[crate::common::generate::edits::Edit],
) -> Option<Document> {
    let fixture = FIXTURES[file];
    let path = SpecPath::new(fixture.path);
    let mut files = fixture_files().clone();
    let bytes = edited(fixture.top, &files[&path], Side::Base, grown);
    let bytes = edited(fixture.top, &bytes, Side::Ours, edits);
    files.insert(path, bytes);
    if let Ok(formatted) = loftspec::change::fmt::format(&files) {
        files.extend(formatted.changed);
    }
    codec::read(&files).ok()
}

/// A generated document that writes and reads back as it is; none where an edit left one that
/// does not.
pub fn generated() -> impl Strategy<Value = Option<Document>> {
    let files = (
        0..FIXTURES.len(),
        proptest::collection::vec(growth(), 0..=12),
        proptest::collection::vec(edit(), 0..=6),
    )
        .prop_map(|(file, grown, edits)| file_edited(file, &grown, &edits));
    let documents = proptest::collection::vec(doc_edit(), 0..=8).prop_map(|edits| {
        let document = doc_edited(&rich_document(), &edits);
        codec::read(&codec::write(&document)).ok()
    });
    prop_oneof![files, documents]
}

//! The text form (FG-2): a `spec/` tree read into a document and a document written back
//! as files in canonical layout. The writer yields paths and bytes; writing them to disk
//! belongs to a store (CMP-4).

mod conflicts;
mod copy_of;
mod error;
pub mod field;
mod files;
mod held;
mod own_record;
mod record;
mod records;
mod resolve;
pub mod schema;
mod settle_field;
mod strict;
mod unresolve;

use crate::paths::{LABELS, Role, SpecPath};
pub use conflicts::conflict_owner;
pub use copy_of::{CopyError, copy_of};
pub use error::{Problem, ReadError, Site, site_fields, write_sites};
pub use files::layout::{Sites, read_tree};
pub(crate) use files::layout::{check_tree, parse_files};
pub(crate) use files::monitoring::{BindingPlaces, ChoicePlaces, SitedBinding};
pub use files::monitoring::{SitedDeclaration, read_declaration, read_declaration_sited};
pub(crate) use files::node_files::{Under, filed_in_order, listed, node_files};
pub use files::{Content, Files, Tree, companions};
pub(crate) use files::{keyed_records, read_file, write_files};
pub(crate) use held::write_and_read;
pub use own_record::{OwnRecord, own_record, own_record_digest, own_records};
pub use record::{ConflictRec, Mode, Rec, Val};
pub(crate) use record::{has_variants, holder_path, variant_holds};
pub(crate) use records::records;
pub use resolve::resolve;
pub(crate) use settle_field::{FieldRefusal, settle_field};
pub use unresolve::unresolve;

pub(crate) use files::canon::canonicalize;
pub(crate) use resolve::nodes::statement_of;
pub(crate) use strict::Strict;

use crate::model::document::Document;

/// Reads a `spec/` tree into a document, as every role but the formatter does.
///
/// # Errors
///
/// Every read error the tree holds (RQ-30..RQ-33, RQ-65, RQ-4), or else, in each file, the
/// first reference the model cannot hold.
pub fn read(files: &Files) -> Result<Document, Vec<ReadError>> {
    read_sited(files).map(|(document, _)| document)
}

/// Reads one copy of another document's Interface on its own, from its handle, its Interface's
/// slug and the bytes of its file, into the copy that reading the tree that holds it gives.
///
/// # Errors
///
/// The error reading the tree reports for that file: it does not read as a copy, its
/// Interface's slug is not `slug`, or its Interface does not hash to its `interfaceHash`.
pub fn read_copy(
    handle: &str,
    slug: &str,
    bytes: &[u8],
) -> Result<crate::model::copy::Copy, ReadError> {
    let role = Role::Copy {
        handle: handle.to_owned(),
        slug: slug.to_owned(),
    };
    resolve::copies::read(&role.path(), &role, bytes)
}

/// Reads a `spec/` tree into a document, with the site of every key it carries.
///
/// # Errors
///
/// As [`read`].
pub fn read_sited(files: &Files) -> Result<(Document, Sites), Vec<ReadError>> {
    let tree = read_tree(files)?;
    let document = resolve(&tree)?;
    Ok((document, Sites::of(&tree)))
}

/// Writes a document as the files of its `spec/` tree, in canonical layout.
#[must_use]
pub fn write(document: &Document) -> Files {
    write_files(&canonical_tree(document))
}

/// The tree of a document's records in canonical layout, as the writer writes them.
pub(crate) fn canonical_tree(document: &Document) -> Tree {
    let mut tree = unresolve(document);
    canonicalize(&mut tree);
    tree
}

/// Writes a document as [`write`](fn@write) does, with the site of every key its files carry, as
/// reading those files back gives it, without reading them.
#[must_use]
pub fn write_sited(document: &Document) -> (Files, Sites) {
    let (_, files, sites) = written(document);
    (files, sites)
}

/// A document's canonical tree, the files the writer writes from it and the sites of the keys
/// they carry.
pub(crate) fn written(document: &Document) -> (Tree, Files, Sites) {
    let tree = canonical_tree(document);
    let (files, keys) = files::write_files_keyed(&tree);
    let sites = Sites::written(keys);
    (tree, files, sites)
}

/// The site of every key the files the writer writes for a document carry, as reading those
/// files back gives it, without reading them.
#[must_use]
pub fn sites(document: &Document) -> Sites {
    write_sited(document).1
}

/// One file's content in canonical layout, exactly as [`write`](fn@write) writes that file.
pub(crate) fn write_content(path: &SpecPath, role: Role, content: Content) -> Vec<u8> {
    let mut tree = Tree::default();
    tree.files.insert(path.clone(), (role, content));
    canonicalize(&mut tree);
    write_files(&tree)
        .remove(path)
        .expect("the writer writes the file")
}

/// The copies a tree holds that read; the reader reports the others.
pub(crate) fn copies_of(tree: &Tree) -> Vec<crate::model::copy::Copy> {
    resolve::copies::copies(tree).0
}

/// The bytes of `spec/labels.yaml` alone, exactly as [`write`](fn@write) writes them, without
/// writing the rest of the tree.
#[must_use]
pub fn write_labels(document: &Document) -> Vec<u8> {
    let mut tree = unresolve::unresolve_labels(document);
    canonicalize(&mut tree);
    write_files(&tree)
        .remove(&SpecPath::new(LABELS))
        .expect("the writer writes the bindings")
}

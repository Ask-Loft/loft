//! A document's written tree read without parsing its files: the records the writer builds are
//! the records the strict reader would read from the files it writes, but for their positions,
//! so where they hold only what that reader accepts they are checked and resolved as they are,
//! and the sites of their keys come from the writer; a file whose records hold conflict records
//! is read on its own, since the reader checks a conflict's field and sides, and so is a file
//! beside the document. Otherwise the files are read, so that every error is the reader's own, at
//! its site.

use super::error::ReadError;
use super::files::layout::{Sites, check_tree};
use super::files::{Files, Tree, keyed_records, read_file};
use super::record::{Mode, Rec};
use super::resolve::resolve;
use super::{read_sited, written};
use crate::model::document::{Companions, Document};
use crate::paths::{LINT, MONITORING, SpecPath};

/// The document and the sites reading a tree gives, or every read error it holds.
pub(crate) type Read = Result<(Document, Sites), Vec<ReadError>>;

/// The files the writer writes for `document`, with the texts of `companions` in theirs, and what
/// reading them back gives.
pub(crate) fn write_and_read(document: &Document, companions: Companions<&str>) -> (Files, Read) {
    let (mut tree, mut files, sites) = written(document);
    put_beside(&mut files, companions);
    let held = (strictly_held(document, &tree) && read_apart(&mut tree, &files))
        .then(|| check_tree(&tree).and_then(|()| resolve(&tree)))
        .and_then(Result::ok);
    let read = match held {
        Some(read) => Ok((read, sites)),
        None => read_sited(&files),
    };
    (files, read)
}

/// Puts each text of `companions` in its file among `files`.
fn put_beside(files: &mut Files, companions: Companions<&str>) {
    for (name, text) in [(LINT, companions.lint), (MONITORING, companions.monitoring)] {
        if let Some(text) = text {
            files.insert(SpecPath::new(name), text.as_bytes().to_vec());
        }
    }
}

/// Whether the writer's records for `document` hold only what the strict reader accepts of a
/// field's value, beyond what the document's types ensure: a key on every keyed record, a publish
/// branch that is a one-line identifier, a positive publish sequence, and extension data the
/// text form holds.
fn strictly_held(document: &Document, tree: &Tree) -> bool {
    let records = tree
        .files
        .values()
        .flat_map(|(_, content)| content.records());
    let keyed = keyed_records(records)
        .iter()
        .all(|record| record.key().is_some());
    let branch = document
        .publish_branch
        .as_deref()
        .is_none_or(|branch| !branch.is_empty() && !branch.contains('\n'));
    let sequence = document
        .derived_from
        .as_ref()
        .is_none_or(|source| source.publish_sequence > 0);
    let mut ext = true;
    document.walk(&mut |node| {
        ext = ext && crate::base::content::ext::held(node.ext());
    });
    keyed && branch && sequence && ext
}

/// Reads on its own each file beside the document, which the writer's records lack, and, in
/// place of the writer's records, each file whose records hold a conflict record: the reader
/// checks a conflict's field and the shape of its sides, which the document's types leave open,
/// and reads a side as its field's shape reads it. Whether each such file read.
fn read_apart(tree: &mut Tree, files: &Files) -> bool {
    for (path, bytes) in files {
        let written = tree.files.get(path);
        if written.is_some_and(|(_, content)| !content.records().any(holds_conflicts)) {
            continue;
        }
        let Ok(read) = read_file(path, bytes, Mode::Strict) else {
            return false;
        };
        tree.files.insert(path.clone(), read);
    }
    true
}

/// Whether `record` or a record inside it holds a conflict record.
fn holds_conflicts(record: &Rec) -> bool {
    !record.conflicts.is_empty() || record.children().any(holds_conflicts)
}

#[cfg(test)]
mod tests {
    use super::write_and_read;
    use crate::codec::{Files, read, write};
    use crate::model::document::Companions;
    use crate::paths::{LINT, MANIFEST, MONITORING, SpecPath};

    const DOCUMENT: &str = "format: loftspec/1\nalgorithm: sha256-jcs/1\n\
                            documentKey: 00000000-0000-7000-8000-000000000001\n\
                            products:\n  - 00000000-0000-7000-8000-000000000002\n";
    const PRODUCT: &str = "key: 00000000-0000-7000-8000-000000000002\nslug: app\nname: \"App\"\n\
                           body: \"Keeps the books a reader means to read.\"\n";
    const RULES: &str = "rules:\n  - rule: SH-002\n    enabled: false\n";
    const DECLARATION: &str = "sources:\n  - name: shelf\nevents:\n  - name: search\n";

    #[test]
    fn a_document_is_written_with_each_text_given_in_its_file_and_no_file_for_one_not_given() {
        let tree = [(MANIFEST, DOCUMENT), ("products/app/product.yaml", PRODUCT)];
        let tree = tree.map(|(name, text)| (SpecPath::new(name), text.into()));
        let document = read(&Files::from(tree)).unwrap();
        for (lint, monitoring) in [
            (None, None),
            (Some(RULES), None),
            (None, Some(DECLARATION)),
            (Some(RULES), Some(DECLARATION)),
        ] {
            let (files, held) = write_and_read(&document, Companions { lint, monitoring });
            assert_eq!(held.map(|(document, _)| document).as_ref(), Ok(&document));
            let mut expected = write(&document);
            for (name, text) in [(LINT, lint), (MONITORING, monitoring)] {
                expected.extend(text.map(|text| (SpecPath::new(name), text.into())));
            }
            assert_eq!(files, expected);
        }
    }
}

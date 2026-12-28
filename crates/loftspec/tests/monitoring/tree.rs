//! A tree that holds a monitoring declaration: it reads into the document it holds without the
//! file, and a declaration that does not read is a read error of its tree.

use loftspec::change::fmt::format;
use loftspec::codec::{self, companions, read_declaration, read_sited};
use loftspec::inspect::check::{Checked, check};
use loftspec::model::document::Companions;
use loftspec::paths::{MONITORING, SpecPath};

use super::{DECLARED, EXAMPLE, LINT, example_with};
use crate::common::key;
use crate::common::text::{FEATURE, declared, edited, files, linted};

#[test]
fn a_tree_reads_into_the_same_document_with_a_declaration_as_without_it() {
    let without = files();
    for text in [DECLARED, EXAMPLE] {
        let with = declared(&without, Some(text));
        assert_eq!(read_sited(&with).unwrap(), read_sited(&without).unwrap());
        assert_eq!(check(&with), check(&without));
    }
}

#[test]
fn a_tree_holds_a_declaration_exactly_where_it_holds_the_file() {
    for (lint, monitoring) in [
        (None, None),
        (Some(LINT), None),
        (None, Some(EXAMPLE)),
        (Some(LINT), Some(EXAMPLE)),
    ] {
        let files = declared(&linted(&files(), lint), monitoring);
        let held = companions(&files).unwrap();
        assert_eq!(held, Companions { lint, monitoring });
    }
}

/// The bytes of a declaration that does not read, one for each kind of fault.
fn faulty() -> Vec<Vec<u8>> {
    let mut long = DECLARED.to_owned();
    long.push_str(&" ".repeat(262_145 - DECLARED.len()));
    let texts = [
        String::new(),
        format!("# Who sends events.\n{DECLARED}"),
        format!("{DECLARED}owner: shelf\n"),
        example_with("name: duration_ms", "name: duration"),
        example_with("name: shelf-worker", "name: shelf-server.eu_1"),
        example_with("    threshold: 500\n", ""),
        long,
    ];
    let mut faulty: Vec<Vec<u8>> = texts.into_iter().map(String::into_bytes).collect();
    faulty.push(b"sources:\n  - name: \xff\n".to_vec());
    faulty
}

#[test]
fn a_tree_is_refused_with_the_error_that_reading_its_declaration_alone_gives() {
    for bytes in faulty() {
        let alone = vec![read_declaration(&bytes).unwrap_err()];
        let mut files = files();
        files.insert(SpecPath::new(MONITORING), bytes);
        assert_eq!(codec::read(&files), Err(alone.clone()));
        assert_eq!(check(&files), Checked::Unread(alone.clone()));
        assert_eq!(format(&files), Err(alone));
    }
}

#[test]
fn a_faulty_declaration_is_reported_beside_the_error_of_another_file() {
    let broken = edited(FEATURE, "\nslug:", " # a note\nslug:");
    let errors = codec::read(&declared(&broken, Some("events: []\n"))).unwrap_err();
    let named: Vec<&str> = errors
        .iter()
        .map(|error| error.sites[0].path.as_str())
        .collect();
    assert_eq!(named, [MONITORING, FEATURE]);
}

#[test]
fn a_binding_naming_a_key_that_no_quality_attribute_carries_raises_no_read_error() {
    let files = files();
    let (document, sites) = read_sited(&files).unwrap();
    let (absent, requirement) = (key(999), key(4));
    assert_eq!(sites.get(absent), None);
    assert_ne!(sites.get(requirement), None);
    let attribute = "00000000-0000-7000-8000-000000000008";
    for key in [absent, requirement] {
        let text = example_with(attribute, &key.to_string());
        let read = codec::read(&declared(&files, Some(&text)));
        assert_eq!(read.as_ref(), Ok(&document), "{key}");
    }
}

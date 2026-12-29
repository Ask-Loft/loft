//! The files the review packer names beside its units (The review packet): `spec/lint.yaml` and
//! `spec/berth.yaml`, given as texts in memory, each named where the tree and the base differ in
//! it.

use std::num::NonZeroUsize;

use loftspec::codec::Sites;
use loftspec::compare::review::{Page, Version, page};
use loftspec::ids::{ComponentId, CriterionId, DocumentId, NodeId, ProductId};
use loftspec::model::document::{Companions, Document};

use crate::common::{key, small_document};

type Texts = Companions<&'static str>;
/// The texts of a version that holds the text given, where one is, in one file and no other.
type Alone = fn(Option<&'static str>) -> Texts;

/// Each of the two files by its path, with the texts of a version that holds it alone.
const EACH: [(&str, Alone); 2] = [
    ("spec/lint.yaml", |lint| Companions {
        lint,
        monitoring: None,
    }),
    ("spec/berth.yaml", |monitoring| Companions {
        lint: None,
        monitoring,
    }),
];

/// Two texts that differ.
const TEXT: Option<&str> = Some("sources:\n");
const OTHER: Option<&str> = Some("sources: []\n");

/// The texts of a version that holds both files.
const BOTH: Texts = Companions {
    lint: TEXT,
    monitoring: TEXT,
};

/// Page `number`, under `limit`, of the packet of `tree` against `base`, each a document and the
/// texts beside it, narrowed to `node`.
fn paged(
    tree: (&Document, Texts),
    base: Option<(&Document, Texts)>,
    node: Option<NodeId>,
    (limit, number): (usize, usize),
) -> Page {
    let unwritten = Sites::default();
    let version = |(document, companions)| Version {
        document,
        sites: &unwritten,
        companions,
    };
    let number = NonZeroUsize::new(number).unwrap();
    page(version(tree), base.map(version), node, limit, number).unwrap()
}

/// The path of each file `page` names, with its change.
fn named(page: &Page) -> Vec<(String, &'static str)> {
    (page.files.iter())
        .map(|file| (file.path.to_string(), file.change.as_str()))
        .collect()
}

/// Checks that the packet of a tree that holds `tree` in one of the two files, against a base
/// that holds `base` in it, names that file alone, with `change`, or no file where that is none.
fn each_is_named(
    change: Option<&'static str>,
    tree: Option<&'static str>,
    base: Option<&'static str>,
) {
    let document = small_document();
    for (path, beside) in EACH {
        let (tree, base) = ((&document, beside(tree)), (&document, beside(base)));
        let expected: Vec<_> = (change.into_iter())
            .map(|change| (path.to_owned(), change))
            .collect();
        assert_eq!(named(&paged(tree, Some(base), None, (50_000, 1))), expected);
    }
}

#[test]
fn a_file_that_only_the_tree_holds_is_named_as_added() {
    each_is_named(Some("added"), TEXT, None);
}

#[test]
fn a_file_that_only_the_base_holds_is_named_as_removed() {
    each_is_named(Some("removed"), None, TEXT);
}

#[test]
fn a_file_whose_text_differs_from_the_base_s_is_named_as_changed() {
    each_is_named(Some("changed"), TEXT, OTHER);
}

#[test]
fn a_file_whose_text_is_the_base_s_is_not_named() {
    each_is_named(None, TEXT, TEXT);
    each_is_named(None, None, None);
}

#[test]
fn the_two_texts_are_given_in_memory_beside_the_document_of_the_tree_and_of_the_base() {
    let document = small_document();
    let base = Companions {
        lint: OTHER,
        monitoring: None,
    };
    let page = paged(
        (&document, BOTH),
        Some((&document, base)),
        None,
        (50_000, 1),
    );
    assert_eq!(
        named(&page),
        [
            ("spec/lint.yaml".to_owned(), "changed"),
            ("spec/berth.yaml".to_owned(), "added"),
        ]
    );
    assert_eq!(
        (page.units.len(), page.of),
        (0, 1),
        "neither file is a unit"
    );
}

#[test]
fn every_page_names_every_file_that_differs() {
    let (tree, base) = (small_document(), Document::empty(DocumentId::new(key(0))));
    let of_page = |number| {
        let base = (&base, Companions::default());
        paged((&tree, BOTH), Some(base), None, (1, number))
    };
    let first = of_page(1);
    assert_eq!((first.of, first.files.len()), (3, 2));
    for number in 2..=3 {
        assert_eq!(of_page(number).files, first.files, "page {number}");
    }
}

#[test]
fn each_file_that_differs_is_named_whichever_node_the_packet_is_narrowed_to() {
    let document = small_document();
    let nodes: [NodeId; 3] = [
        ProductId::new(key(1)).into(),
        CriterionId::new(key(5)).into(),
        ComponentId::new(key(6)).into(),
    ];
    for node in nodes {
        let base = (&document, Companions::default());
        let page = paged((&document, BOTH), Some(base), Some(node), (50_000, 1));
        let paths: Vec<_> = named(&page).into_iter().map(|(path, _)| path).collect();
        assert_eq!(paths, ["spec/lint.yaml", "spec/berth.yaml"], "{node:?}");
    }
}

#[test]
fn without_a_base_no_file_is_named() {
    let document = small_document();
    let page = paged((&document, BOTH), None, None, (50_000, 1));
    assert_eq!((page.units.len(), page.files.len()), (3, 0));
}

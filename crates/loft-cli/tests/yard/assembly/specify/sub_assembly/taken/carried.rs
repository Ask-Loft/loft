//! What a part carries onto the tree beside its nodes' words: a Component the base already holds,
//! which a later part takes as the base holds it; a node whose kind the main's spec diff changed
//! under its key, written in its new kind; and a category a Constraint of the part is bound to,
//! which the tree's registry gains.

use std::fs;

use serde_json::json;

use super::super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, SERVED, SHARE, SHARE_A_LIST, at_once, main_with, share_it, start,
    sub_git, sub_started, viewed, write_in,
};
use super::{named, part};
use crate::common::Scratch;

/// The Component Catalog that a spec diff adds, its Constraint and the file that holds both.
const CATALOG: &str = "00000000-0000-4000-8000-0000000000c0";
const SMALL: &str = "00000000-0000-4000-8000-0000000000c1";
const CATALOG_FILE: &str = "components/catalog.yaml";

/// Adds Catalog, whose Constraint holds at most `books`, realized by Add a book and, where `shared`
/// says, by Share a list.
fn catalog(scratch: &Scratch, books: &str, shared: bool) {
    let text = format!(
        "key: {CATALOG}\nslug: catalog\nname: \"Catalog\"\nconstraints:\n  - key: {SMALL}\n    \
         name: \"The catalog shall hold at most {books} books.\"\n"
    );
    fs::write(scratch.file(CATALOG_FILE), text).unwrap();
    let realizing = |file: &str, realized: &str| {
        let from = format!("realizes:\n  - {realized}\n");
        scratch.edit(file, &from, &format!("{from}  - {CATALOG}\n"));
    };
    realizing(ADD_A_BOOK_FILE, "00000000-0000-4000-8000-00000000003c");
    if shared {
        realizing(SHARE, "00000000-0000-4000-8000-000000000041");
    }
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_later_part_takes_a_component_the_base_already_holds_as_the_base_holds_it() {
    // Keep a shelf brings Catalog with its Constraint; Share it holds Catalog for Share a list.
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", true);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST, CATALOG]),
    );
    // Keep a shelf merged, and the base revised the Constraint since.
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    for scratch in [&based, &sub] {
        at_once(scratch);
        catalog(scratch, "two thousand", false);
    }
    let git = sub_git(&yard, &sub, &based);
    let (code, started) = start(&yard, &git, (&sub, "share"), &[]);
    assert_eq!(code, Some(0), "{started}");
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let mut written = vec![
        (SHARE_A_LIST.to_owned(), "feature".to_owned()),
        (SERVED.to_owned(), "criterion".to_owned()),
    ];
    written.sort();
    assert_eq!(named(&taken, "written"), written, "{taken}");
    let file = |scratch: &Scratch| fs::read_to_string(scratch.file(CATALOG_FILE)).unwrap();
    assert_eq!(file(&sub), file(&based));
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

/// Gives Catalog [`SMALL`] as a Quality Attribute in place of its Constraint, under the same key.
fn small_as_a_quality(scratch: &Scratch) {
    let text = format!(
        "key: {CATALOG}\nslug: catalog\nname: \"Catalog\"\nqualityAttributes:\n  - key: {SMALL}\n    \
         name: \"The catalog shall answer a search within 2 seconds at the 95th percentile.\"\n    \
         qaKind: latency\n    qualityTarget:\n      metric: \"catalog.search.wall-time\"\n      \
         band:\n        kind: at_most\n        upper: \"2\"\n      unit: \"s\"\n      \
         aggregation: p95\n      scenario: \"a search of a thousand books\"\n      \
         environment: \"the reference machine\"\n"
    );
    fs::write(scratch.file(CATALOG_FILE), text).unwrap();
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_node_of_the_part_whose_kind_the_spec_diff_changed_is_written_in_its_new_kind() {
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", false);
        small_as_a_quality(scratch);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SERVED]),
    );
    // The base holds Catalog with its Constraint, which the main's spec diff makes a Quality
    // Attribute under the same key.
    let (sub, git) = sub_started(&yard, |scratch| catalog(scratch, "a thousand", false));
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let written = fs::read_to_string(sub.file(CATALOG_FILE)).unwrap();
    assert!(written.contains("qualityAttributes:"), "{written}");
    assert!(!written.contains("constraints:"), "{written}");
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

/// Binds Catalog's Constraint [`SMALL`] to the category `storage.size`, which the registry gains.
fn small_bound(scratch: &Scratch) {
    let named = "at most a thousand books.\"\n";
    let binding =
        "    constraintBinding:\n      category: storage.size\n      requiredValue: \"1000\"\n";
    scratch.edit(CATALOG_FILE, named, &format!("{named}{binding}"));
    let mut registry = fs::read_to_string(scratch.file("categories.yaml")).unwrap();
    registry.push_str(
        "- key: 00000000-0000-4000-8000-0000000000c2\n  name: storage.size\n  \
         definition: \"How many books a store holds.\"\n",
    );
    fs::write(scratch.file("categories.yaml"), registry).unwrap();
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_category_a_node_of_the_part_is_bound_to_joins_the_tree_s_registry() {
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", false);
        small_bound(scratch);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SERVED]),
    );
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let registry = fs::read_to_string(sub.file("categories.yaml")).unwrap();
    assert!(registry.contains("name: storage.size"), "{registry}");
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

//! What a `spec-change` view records of what the change reaches in the approved specification:
//! the size of the base, the Features the change touches with the numbers of their criteria, the
//! Components they share with other Features, the accepted decisions on them and the tests linked
//! to what it changes.

use std::fs;

use serde_json::{Value, json};

use super::constraints::ADD_A_BOOK;
use super::reports::report;
use crate::common::yard::{Yard, block};

/// The decision Store a shelf in one file.
const STORE_A_SHELF: &str = "decisions/store-a-shelf-in-one-file.yaml";

/// A criterion of Add a book, its key, and the words a test gives it.
const IN_ORDER: &str = "Books list in the order they were added.";
const IN_ORDER_KEY: &str = "00000000-0000-4000-8000-00000000002c";
const BY_DATE: &str = "Books list by the date they were added.";

/// The impact a `spec-change` view of the tree as it now stands records.
fn impact(yard: &Yard) -> Value {
    report(yard, "spec-change")["impact"].clone()
}

/// The entry of `list` named `name`.
fn named<'a>(list: &'a Value, name: &str) -> &'a Value {
    let entries = list.as_array().unwrap();
    (entries.iter().find(|entry| entry["name"] == name))
        .unwrap_or_else(|| panic!("no {name}: {list}"))
}

/// The names of the entries of `list`.
fn names(list: &Value) -> Vec<&str> {
    let entries = list.as_array().unwrap().iter();
    entries
        .map(|entry| entry["name"].as_str().unwrap())
        .collect()
}

/// Rewords one criterion of Add a book and adds another beside it.
fn reword_and_add(yard: &Yard) {
    let added = format!("{BY_DATE}\"\n      - name: \"A book added twice lists once.");
    yard.scratch.edit(ADD_A_BOOK, IN_ORDER, &added);
    let formatted = yard.scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_spec_change_view_records_each_feature_it_touches_with_the_criteria_it_held_and_those_changed()
{
    let yard = Yard::with_spec();
    reword_and_add(&yard);
    let impact = impact(&yard);
    assert_eq!(
        impact["base"],
        json!({"features": 3, "requirements": 6, "criteria": 7}),
        "the base, without what the change adds"
    );
    let product = named(&impact["products"], "Reading List");
    assert_eq!([&product["held"], &product["criteria"]], [3, 7]);
    let touched = named(&product["features"], "Add a book");
    assert_eq!(touched["touched"], true);
    assert_eq!(
        touched["change"],
        Value::Null,
        "its own content is the same"
    );
    assert_eq!(
        touched["criteria"],
        json!({"held": 3, "added": 1, "changed": 1, "removed": 0})
    );
    let left = named(&product["features"], "Share a list");
    assert_eq!(left["touched"], false);
    assert_eq!(left["criteria"]["changed"], 0);
}

#[test]
fn a_spec_change_view_of_no_change_records_no_feature_component_decision_or_test() {
    let impact = impact(&Yard::with_spec());
    assert_eq!(impact["products"][0]["features"], Value::Null);
    for list in ["components", "decisions", "tests"] {
        assert_eq!(impact[list], json!([]), "{list}");
    }
}

#[test]
fn a_spec_change_view_records_the_components_of_a_touched_feature_with_the_others_that_realize_them()
 {
    let yard = Yard::with_spec();
    reword_and_add(&yard);
    let impact = impact(&yard);
    assert_eq!(names(&impact["components"]), ["Shelf store"]);
    let store = named(&impact["components"], "Shelf store");
    assert_eq!(names(&store["touched"]), ["Add a book"]);
    assert_eq!(names(&store["others"]), ["Remove a book"]);
    assert_eq!(store["change"], Value::Null);
}

#[test]
fn a_spec_change_view_records_a_changed_component_with_the_features_that_realize_it() {
    let yard = Yard::with_spec();
    yard.scratch.edit(
        "components/link-service.yaml",
        "name: \"Link service\"",
        "name: \"Share service\"",
    );
    let impact = impact(&yard);
    let service = named(&impact["components"], "Share service");
    assert_eq!(service["change"], "changed");
    assert_eq!(names(&service["others"]), ["Share a list"]);
}

#[test]
fn a_spec_change_view_records_the_accepted_decisions_on_what_it_touches_and_no_other() {
    let yard = Yard::with_spec();
    reword_and_add(&yard);
    let impact = impact(&yard);
    assert_eq!(
        names(&impact["decisions"]),
        ["Store a shelf in one file"],
        "and not the retired Keep a change log, which decided on the same Requirement"
    );
    let on = &impact["decisions"][0]["on"];
    assert_eq!([&on[0]["label"], &on[0]["kind"]], ["RQ-2", "requirement"]);
    yard.scratch
        .edit(STORE_A_SHELF, "  kind: accepted\n", "  kind: retired\n");
    yard.scratch.edit(
        STORE_A_SHELF,
        "  outcome: \"One JSON file per shelf.\"\n",
        "  outcome: \"One JSON file per shelf.\"\n  rationale: \"Shelves move to a database.\"\n",
    );
    let batch = r#"[{"id": "v2", "kind": "loft", "stage": "shape", "view": "spec-change"}]"#;
    yard.write("s1", batch, &[]);
    let read = yard.read("s1", &["--reports"]);
    let retired = &block(&read, "v2")["version"]["body"]["report"]["impact"]["decisions"];
    assert_eq!(
        *retired,
        json!([]),
        "one the change retires is no longer to keep to"
    );
}

#[test]
fn a_spec_change_view_records_the_tests_linked_to_each_node_it_changes() {
    let yard = Yard::with_spec();
    let other = "00000000-0000-4000-8000-000000000029";
    let link = |key: &str, test: &str| {
        format!(
            "  - node: {key}\n    tests:\n      - file: \"tests/shelf.rs\"\n        name: \"{test}\"\n"
        )
    };
    let trace = format!(
        "format: loft-trace/2\nlinks:\n{}{}",
        link(IN_ORDER_KEY, "books_list_in_order"),
        link(other, "a_book_appears"),
    );
    fs::write(yard.scratch.0.join("loft.trace.yaml"), trace).unwrap();
    reword_and_add(&yard);
    let impact = impact(&yard);
    assert_eq!(names(&impact["tests"]), [BY_DATE]);
    assert_eq!(
        impact["tests"][0]["tests"],
        json!([{"file": "tests/shelf.rs", "name": "books_list_in_order"}])
    );
}

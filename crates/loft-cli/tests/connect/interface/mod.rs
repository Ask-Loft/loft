//! Interfaces through `loft`: found by `loft find`, listed by `loft status` against a base,
//! reviewed as the scope of their Requirements and rendered, over the Reading List with an
//! Interface its Shelf store provides.

mod add;
mod add_refusals;
mod remote_refusals;
mod remove;
mod status;
mod update;

use std::fs;

use serde_json::Value;

use crate::common::base::based_on_now;
use crate::common::remote::interfaces::{ANSWER, FILE, LOOKUP, PROMISE, SHELF_STORE, add_lookup};
use crate::common::status::{json, status};
use crate::common::{Scratch, schema, stderr, stdout};

fn with_lookup() -> Scratch {
    let scratch = Scratch::with_reading_list();
    add_lookup(&scratch);
    let output = scratch.loft(&["fmt", "--check"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    scratch
}

#[test]
fn an_interface_is_found_by_its_slug_and_its_name_with_the_kind_interface() {
    let scratch = with_lookup();
    for query in ["shelf-lookup", "SHELF LOOKUP", LOOKUP] {
        let output = scratch.loft(&["find", query, "--format", "json"]);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{query}: {}",
            stderr(&output)
        );
        let document = schema::conforming(&output.stdout, crate::schema_json!("find"));
        let found = &document["matches"][0];
        assert_eq!(found["key"], LOOKUP, "{query}");
        assert_eq!(found["kind"], "interface", "{query}");
        assert_eq!(found["path"], format!("spec/{FILE}"), "{query}");
    }
}

#[test]
fn an_added_interface_and_what_it_holds_are_listed_added_against_a_base() {
    let scratch = Scratch::with_reading_list();
    let git = based_on_now(&scratch);
    add_lookup(&scratch);
    let document = json(&status(
        &scratch,
        &["--base", "develop", "--format", "json"],
        &git,
    ));
    let added: Vec<(&str, &str)> = document["base"]["added"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            (
                node["key"].as_str().unwrap(),
                node["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        added,
        [
            (LOOKUP, "interface"),
            (PROMISE, "requirement"),
            (ANSWER, "criterion")
        ]
    );
    let changed: Vec<&str> = document["base"]["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["kind"].as_str().unwrap())
        .collect();
    assert_eq!(changed, ["component"]);
}

#[test]
fn an_interface_is_the_scope_of_a_review_unit_of_kind_interface() {
    let scratch = with_lookup();
    let output = scratch.loft(&["review", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let document = schema::conforming(&output.stdout, crate::schema_json!("review"));
    let unit = document["units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["scope"]["node"]["key"] == LOOKUP)
        .unwrap_or_else(|| panic!("no unit of the Interface in {document}"));
    assert_eq!(unit["scope"]["node"]["kind"], "interface");
    let assertions: Vec<&Value> = unit["assertions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|assertion| &assertion["key"])
        .collect();
    assert_eq!(assertions, [PROMISE, ANSWER]);
}

#[test]
fn a_reviewed_component_carries_the_interfaces_it_provides_and_requires() {
    let scratch = with_lookup();
    let output = scratch.loft(&["review", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let document = schema::conforming(&output.stdout, crate::schema_json!("review"));
    let store = document["units"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|unit| unit["realizes"].as_array().unwrap())
        .map(|realized| &realized["component"]["node"])
        .find(|node| node["key"] == SHELF_STORE)
        .unwrap_or_else(|| panic!("the Shelf store is realized by no unit in {document}"));
    assert_eq!(store["provides"], serde_json::json!([LOOKUP]));
    assert_eq!(store["requires"], serde_json::json!([]));
    let lookup = document["units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["scope"]["node"]["key"] == LOOKUP)
        .unwrap();
    assert!(lookup["scope"]["node"].get("provides").is_none());
}

#[test]
fn a_render_writes_the_interfaces_section_and_the_provides_line() {
    let scratch = with_lookup();
    let output = scratch.loft(&["render"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let markdown = fs::read_to_string(scratch.0.join("docs/spec.md")).unwrap();
    assert!(markdown.contains("\n## Interfaces\n"), "{markdown}");
    assert!(markdown.contains(" · Shelf lookup\n"), "{markdown}");
    assert!(markdown.contains("\nProvides: "), "{markdown}");
    assert_eq!(stdout(&output), "docs/spec.md\ndocs/spec.json\n");
}

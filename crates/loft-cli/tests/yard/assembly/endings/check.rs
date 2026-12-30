//! `loft yard assembly check` as a repository's CI runs it on a pull request: it fails while the
//! tree brings into the base revision a dropped Assembly the base does not hold, asking git
//! whether the base holds each one's Yard Log, and passes otherwise, saying so where the tree
//! holds no Yard Log at all. The base revision is a required argument.

use std::process::Output;

use serde_json::{Value, json};

use super::{branch_of, dropped};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::{assembly, started};

/// Runs `loft yard assembly check` with `args`.
fn check(yard: &Yard, args: &[&str]) -> (Output, Value) {
    let mut all = vec!["assembly", "check"];
    all.extend_from_slice(args);
    let output = yard.run(&all);
    let checked = document("assembly-check", &output);
    (output, checked)
}

/// An Assembly dropped in a repository whose revision `main` holds its Yard Log.
fn dropped_and_on_main() -> Yard {
    let mut yard = started();
    dropped(&yard, &["Not wanted."]);
    yard.git = yard.held_by(yard.git.clone(), "main", &branch_of(&yard));
    yard
}

#[test]
fn a_dropped_assembly_fails_the_check_where_the_base_revision_holds_another_yard_log_at_its_path() {
    let mut yard = started();
    dropped(&yard, &["Not wanted."]);
    let earlier = started();
    let (root, text) = earlier.root_of(&branch_of(&earlier));
    yard.git = yard.git.clone().holding("main", &root, &text);
    let (output, checked) = check(&yard, &["--base", "main"]);
    assert_eq!(output.status.code(), Some(1), "{checked}");
    assert_eq!(checked["outcome"], "failed");
    assert_eq!(checked["dropped"][0]["onBase"], false, "{checked}");
}

#[test]
fn a_dropped_assembly_the_base_revision_does_not_hold_fails_the_check_named_with_its_branch() {
    let yard = dropped_and_on_main();
    let read = yard.read("s1", &[]);
    let (output, checked) = check(&yard, &["--base", "origin/develop"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(checked["outcome"], "failed", "{checked}");
    assert_eq!(checked["errors"], json!([]));
    let named = &checked["dropped"][0];
    assert_eq!(named["key"], read["yardLog"]["assembly"]["key"], "{named}");
    assert_eq!(named["name"], read["yardLog"]["assembly"]["name"]);
    assert_eq!(named["branch"], read["branch"]);
    assert_eq!(named["onBase"], false);
}

#[test]
fn a_dropped_assembly_the_base_revision_already_holds_is_reported_and_passes() {
    let yard = dropped_and_on_main();
    let (output, checked) = check(&yard, &["--base", "main"]);
    assert!(output.status.success(), "{checked}");
    assert_eq!(checked["outcome"], "passed");
    assert_eq!(checked["dropped"][0]["onBase"], true, "{checked}");
}

#[test]
fn a_tree_with_no_dropped_assembly_passes_and_one_with_no_yard_log_says_so() {
    let yard = started();
    assert_eq!(assembly(&yard)["state"], "at work");
    let (output, checked) = check(&yard, &["--base", "main"]);
    assert!(output.status.success(), "{checked}");
    assert_eq!(checked["outcome"], "passed");
    assert_eq!(checked["yardLog"], true);
    assert_eq!(checked["dropped"], json!([]));
    assert!(checked.get("note").is_none(), "{checked}");
    let empty = Yard::new();
    let (output, checked) = check(&empty, &["--base", "main"]);
    assert!(output.status.success(), "{checked}");
    assert_eq!(checked["outcome"], "passed");
    assert_eq!(checked["yardLog"], false);
    let note = checked["note"].as_str().unwrap();
    assert!(note.contains("holds no Yard Log under `.yard/`"), "{note}");
}

#[test]
fn the_check_without_a_base_revision_is_a_usage_error() {
    let yard = dropped_and_on_main();
    let output = yard.run(&["assembly", "check"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("--base"), "{error}");
}

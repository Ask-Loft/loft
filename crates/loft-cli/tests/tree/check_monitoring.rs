//! `loft check` over a tree that holds `spec/berth.yaml` (the `loft check` Feature and "Lint rules
//! of monitoring bindings"): a fault of a monitoring binding is a finding at its line there, in
//! text and in JSON, and against a base each tree's declaration is judged by that tree.

use std::fs;

use loftspec::paths::MONITORING;
use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use crate::common::base::based_on_now;
use crate::common::{EPOCH, Scratch, schema, stdout};

/// The Feature that holds the Quality Attribute that the declaration reads.
const FEATURE: &str = "products/reading-list/shelf/add-a-book.yaml";
const SAMPLED: &str = "verificationFate: sampled";
const MONITORED: &str = "verificationFate: monitored";

/// A declaration whose one binding applies where its Quality Attribute is monitored.
const DECLARATION: &str = "\
sources:
  - name: reading-list-app
events:
  - name: book_added
    measures:
      - name: duration_ms
bindings:
  - name: time_to_add_a_book
    qualityAttribute: 00000000-0000-4000-8000-00000000002d
    event: book_added
    reading: p95
    measure: duration_ms
    window: 24h
";

/// The Reading List with [`DECLARATION`], its Quality Attribute monitored where `monitored`.
fn declaring(monitored: bool) -> Scratch {
    let scratch = Scratch::with_reading_list();
    fs::write(scratch.file(MONITORING), DECLARATION).unwrap();
    if monitored {
        scratch.edit(FEATURE, SAMPLED, MONITORED);
    }
    scratch
}

/// The document of `loft check --format json` with `args`, against `git` where one is given.
fn checked(scratch: &Scratch, args: &[&str], git: Option<&GitScenario>) -> Value {
    let mut all = vec!["check", "--format", "json"];
    all.extend_from_slice(args);
    let output = scratch.loft_with(&all, git, &Clock::fixed(EPOCH));
    schema::conforming(&output.stdout, crate::schema_json!("check"))
}

/// The entries of `listed` in `document` that are about the declaration.
fn about_the_declaration(document: &Value, listed: &str) -> Vec<Value> {
    let entries = document[listed].as_array().unwrap().iter();
    let path = format!("spec/{MONITORING}");
    entries
        .filter(|finding| finding["path"] == path.as_str())
        .cloned()
        .collect()
}

#[test]
fn a_fault_of_a_binding_is_printed_at_its_line_of_the_declaration() {
    let scratch = declaring(false);
    let printed = stdout(&scratch.loft(&["check"]));
    let first = printed.lines().next().unwrap();
    assert!(first.starts_with("spec/berth.yaml:9:23: "), "{printed}");
    assert!(first.contains(": warning V2-015: "), "{printed}");
    assert!(
        first.ends_with(" `time_to_add_a_book.qualityAttribute`"),
        "{printed}"
    );
}

#[test]
fn a_fault_of_a_binding_stands_in_json_at_its_own_line_beside_that_of_its_quality_attribute() {
    let document = checked(&declaring(false), &[], None);
    let [finding] = &about_the_declaration(&document, "findings")[..] else {
        panic!("one finding about the declaration: {document}");
    };
    assert_eq!(
        (&finding["line"], &finding["column"]),
        (&json!(9), &json!(23))
    );
    assert_eq!(finding["rule"], "V2-015");
    assert_eq!(finding["term"], "time_to_add_a_book.qualityAttribute");
    let attribute = json!([{
        "key": "00000000-0000-4000-8000-00000000002d",
        "path": format!("spec/{FEATURE}"),
        "line": 32,
        "column": 10,
    }]);
    assert_eq!(finding["subjects"], attribute);
}

#[test]
fn a_declaration_whose_bindings_apply_is_checked_clean_and_a_fault_fails_at_warning() {
    for (monitored, code) in [(true, 0), (false, 1)] {
        let output = declaring(monitored).loft(&["check", "--fail-on", "warning"]);
        assert_eq!(output.status.code(), Some(code), "{}", stdout(&output));
    }
}

#[test]
fn each_tree_s_declaration_is_judged_by_the_quality_attributes_of_that_tree() {
    let against = |scratch: &Scratch, git: &GitScenario| {
        checked(scratch, &["--baseline", "develop"], Some(git))
    };
    // The base's own document leaves its binding at fault, which the tree's has put right.
    let scratch = declaring(false);
    let git = based_on_now(&scratch);
    scratch.edit(FEATURE, SAMPLED, MONITORED);
    let document = against(&scratch, &git);
    assert_eq!(
        about_the_declaration(&document, "findings"),
        Vec::<Value>::new()
    );
    let resolved = about_the_declaration(&document, "resolved");
    assert_eq!(resolved.len(), 1, "{document}");
    assert_eq!(resolved[0]["rule"], "V2-015");
    // The other way round, the tree introduces the fault under a declaration it did not touch.
    let scratch = declaring(true);
    let git = based_on_now(&scratch);
    scratch.edit(FEATURE, MONITORED, SAMPLED);
    let document = against(&scratch, &git);
    let found = about_the_declaration(&document, "findings");
    assert_eq!(found.len(), 1, "{document}");
    assert_eq!(found[0]["change"], "introduced");
    assert_eq!(
        about_the_declaration(&document, "resolved"),
        Vec::<Value>::new()
    );
}

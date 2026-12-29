//! What the commands that compare the tree with a base revision say of the files beside the
//! document, `spec/lint.yaml` and `spec/berth.yaml` (the `loft status` and `loft review`
//! Features): neither holds a node, so each is named by its path where it was added, changed or
//! removed.

use std::fs;
use std::process::Output;

use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use crate::common::base::{BESIDE, COMMIT, based_on_now};
use crate::common::status::{json as document, status};
use crate::common::{EPOCH, Scratch, schema, stderr, stdout};

const FEATURE: &str = "products/reading-list/shelf/remove-a-book.yaml";
/// The criterion AC-5 of the Feature "Remove a book", with its name.
const GONE: &str = "00000000-0000-4000-8000-000000000031";
const PLAIN: &str = "A removed book no longer lists.";
const RENAMED: &str = "A removed book no longer shows.";

/// Has the tree hold `text` in the file `path` of `spec/`, or no such file where that is none.
fn hold(scratch: &Scratch, path: &str, text: Option<&str>) {
    let file = scratch.file(path);
    match text {
        Some(text) => fs::write(file, text).unwrap(),
        None if file.exists() => fs::remove_file(file).unwrap(),
        None => {}
    }
}

/// A tree that holds `now` in the file `path` of `spec/`, and the repository whose base for
/// `develop` holds `then` in it and is otherwise the same.
fn apart(path: &str, then: Option<&str>, now: Option<&str>) -> (Scratch, GitScenario) {
    let scratch = Scratch::with_reading_list();
    hold(&scratch, path, then);
    let git = based_on_now(&scratch);
    hold(&scratch, path, now);
    (scratch, git)
}

/// A tree that added `spec/berth.yaml` and changed `spec/lint.yaml` since the base for `develop`.
fn both_apart() -> (Scratch, GitScenario) {
    let [(lint, one, other), (monitoring, declared, _)] = BESIDE;
    let (scratch, git) = apart(lint, Some(one), Some(other));
    hold(&scratch, monitoring, Some(declared));
    (scratch, git)
}

/// What `loft status --base develop --format json` says of the base.
fn base(scratch: &Scratch, git: &GitScenario) -> Value {
    let output = status(scratch, &["--base", "develop", "--format", "json"], git);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    document(&output)["base"].clone()
}

/// What `loft review --base develop` with `args` prints.
fn review(scratch: &Scratch, git: &GitScenario, args: &[&str]) -> Output {
    let mut all = vec!["review", "--base", "develop"];
    all.extend_from_slice(args);
    let output = scratch.loft_with(&all, Some(git), &Clock::fixed(EPOCH));
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    output
}

/// The document of `loft review --base develop --format json`.
fn packet(scratch: &Scratch, git: &GitScenario) -> Value {
    let output = review(scratch, git, &["--format", "json"]);
    schema::conforming(&output.stdout, crate::schema_json!("review"))
}

/// The list that names the file `path` of `spec/` alone, as `change`.
fn alone(path: &str, change: &str) -> Value {
    json!([{ "path": format!("spec/{path}"), "change": change }])
}

#[test]
fn status_reports_a_file_that_the_tree_holds_and_the_base_does_not_as_added() {
    for (path, text, _) in BESIDE {
        let (scratch, git) = apart(path, None, Some(text));
        assert_eq!(base(&scratch, &git)["files"], alone(path, "added"));
    }
}

#[test]
fn status_reports_a_file_that_the_base_holds_and_the_tree_does_not_as_removed() {
    for (path, text, _) in BESIDE {
        let (scratch, git) = apart(path, Some(text), None);
        assert_eq!(base(&scratch, &git)["files"], alone(path, "removed"));
    }
}

#[test]
fn status_reports_a_file_whose_text_differs_from_the_base_s_as_changed() {
    for (path, text, other) in BESIDE {
        let (scratch, git) = apart(path, Some(text), Some(other));
        assert_eq!(base(&scratch, &git)["files"], alone(path, "changed"));
    }
}

#[test]
fn status_does_not_report_a_file_whose_text_is_the_base_s_beside_one_that_changed() {
    let [(lint, kept, _), (monitoring, text, other)] = BESIDE;
    let (scratch, git) = apart(lint, Some(kept), Some(kept));
    hold(&scratch, monitoring, Some(text));
    assert_eq!(base(&scratch, &git)["files"], alone(monitoring, "added"));
    let git = based_on_now(&scratch);
    hold(&scratch, monitoring, Some(other));
    assert_eq!(base(&scratch, &git)["files"], alone(monitoring, "changed"));
}

#[test]
fn status_gives_an_empty_list_of_files_when_neither_differs_from_the_base_s() {
    let [(lint, one, _), (monitoring, declared, _)] = BESIDE;
    let scratch = Scratch::with_reading_list();
    let git = based_on_now(&scratch);
    assert_eq!(base(&scratch, &git)["files"], json!([]), "neither is held");
    hold(&scratch, lint, Some(one));
    hold(&scratch, monitoring, Some(declared));
    let git = based_on_now(&scratch);
    assert_eq!(
        base(&scratch, &git)["files"],
        json!([]),
        "both are the same"
    );
}

#[test]
fn status_reports_each_file_by_its_path_and_change_apart_from_the_nodes_and_decisions() {
    let (scratch, git) = both_apart();
    scratch.edit(FEATURE, PLAIN, RENAMED);
    let base = base(&scratch, &git);
    assert_eq!(
        base["files"],
        json!([
            { "path": "spec/lint.yaml", "change": "changed" },
            { "path": "spec/berth.yaml", "change": "added" },
        ])
    );
    let changed = base["changed"].as_array().unwrap();
    assert_eq!(changed.len(), 1, "{base}");
    assert_eq!(changed[0]["key"], GONE);
    for list in ["added", "removed"] {
        assert_eq!(base[list], json!([]), "{list}");
    }
}

#[test]
fn the_status_line_that_names_the_base_names_each_file_and_how_it_changed() {
    let (scratch, git) = both_apart();
    let text = stdout(&status(&scratch, &["--base", "develop"], &git));
    let line = format!(
        "base: develop at {COMMIT}: 0 added, 0 changed, 0 removed; \
         spec/lint.yaml changed, spec/berth.yaml added"
    );
    assert!(text.lines().any(|each| each == line), "{text}");
}

#[test]
fn without_a_base_status_gives_no_list_of_files_and_names_neither() {
    let (scratch, git) = both_apart();
    let output = status(&scratch, &["--format", "json"], &git);
    assert_eq!(document(&output).get("base"), None);
    let text = stdout(&status(&scratch, &[], &git));
    assert!(!text.contains("spec/berth.yaml"), "{text}");
    assert!(!text.contains("spec/lint.yaml"), "{text}");
}

#[test]
fn a_review_that_names_a_file_is_packed_whether_or_not_its_page_holds_a_unit() {
    let (scratch, git) = both_apart();
    let document = packet(&scratch, &git);
    assert_eq!(document["units"], json!([]));
    assert_eq!(document["outcome"], "packed");
    scratch.edit(FEATURE, PLAIN, RENAMED);
    let document = packet(&scratch, &git);
    assert_eq!(document["units"].as_array().unwrap().len(), 1);
    assert_eq!(document["outcome"], "packed");
}

#[test]
fn a_review_lists_each_file_that_differs_by_its_path_and_how_it_changed() {
    for (path, text, other) in BESIDE {
        for (then, now, change) in [
            (None, Some(text), "added"),
            (Some(text), Some(other), "changed"),
            (Some(text), None, "removed"),
        ] {
            let (scratch, git) = apart(path, then, now);
            assert_eq!(packet(&scratch, &git)["files"], alone(path, change));
        }
    }
}

#[test]
fn a_review_gives_an_empty_list_of_files_when_neither_differs_or_no_base_is_given() {
    let (scratch, git) = both_apart();
    let output = scratch.loft(&["review", "--format", "json"]);
    let document = schema::conforming(&output.stdout, crate::schema_json!("review"));
    assert_eq!(document["files"], json!([]), "no base is given");
    let same = based_on_now(&scratch);
    let document = packet(&scratch, &same);
    assert_eq!(document["files"], json!([]), "both are the same");
    assert_eq!(document["outcome"], "empty");
    assert_ne!(packet(&scratch, &git)["files"], json!([]));
}

#[test]
fn a_review_s_index_gives_each_file_a_line_with_its_path_and_change_above_the_units() {
    let (scratch, git) = both_apart();
    scratch.edit(FEATURE, PLAIN, RENAMED);
    let text = stdout(&review(&scratch, &git, &[]));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert_eq!(
        lines[..2],
        ["spec/lint.yaml  changed", "spec/berth.yaml  added"]
    );
    assert!(lines[2].contains("  Remove a book  "), "{text}");
    assert_eq!(lines[3], "page 1 of 1");
}

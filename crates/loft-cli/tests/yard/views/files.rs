//! What a `spec-change` and a `publish` view record of the files beside the document,
//! `spec/lint.yaml` and `spec/berth.yaml`, which no node or decision tells of: each that
//! differs from the version the view compares with, by its path and how it changed, and their
//! number among the lists a read counts.

use serde_json::json;

use super::reports::{published_now, report};
use super::{batch, change_a_criterion};
use crate::common::yard::{Yard, block, files};

#[test]
fn a_spec_change_view_records_each_file_that_differs_from_the_base_s_by_path_and_change() {
    let yard = files::with_a_lint_configuration();
    files::change(&yard);
    let base = &report(&yard, "spec-change")["status"]["base"];
    assert_eq!(base["revision"], "develop");
    assert_eq!(base["files"], files::changed());
}

/// A repository whose last publish holds `spec/lint.yaml` and no `spec/berth.yaml`.
fn published() -> Yard {
    let mut yard = files::with_a_lint_configuration();
    yard.git = published_now(&yard, yard.git.clone());
    yard
}

#[test]
fn a_publish_view_records_each_file_that_differs_from_the_last_publish_s_by_path_and_change() {
    let same = report(&published(), "publish");
    assert_eq!(same["status"]["base"]["files"], json!([]));
    let yard = published();
    files::change(&yard);
    let differs = report(&yard, "publish");
    assert_eq!(differs["status"]["base"]["files"], files::changed());
}

/// The number of items of each list of the report of a new block of `view`, by the list's path,
/// as a read without the reports gives them.
fn counts(yard: &Yard, view: &str) -> Vec<(String, u64)> {
    yard.write("s1", &batch(view, ""), &[]);
    let read = yard.read("s1", &[]);
    let counts = &block(&read, "v1")["version"]["body"]["reportCounts"];
    (counts.as_array().unwrap().iter())
        .map(|count| {
            let list = count["list"].as_str().unwrap().to_owned();
            (list, count["items"].as_u64().unwrap())
        })
        .collect()
}

#[test]
fn a_read_counts_the_files_of_a_spec_change_and_of_a_publish_report_among_their_lists() {
    for view in ["spec-change", "publish"] {
        let yard = published();
        files::change(&yard);
        change_a_criterion(&yard);
        let counts = counts(&yard, view);
        for (list, items) in [("status.base.files", 2), ("status.base.changed", 1)] {
            assert!(
                counts.contains(&(list.to_owned(), items)),
                "{view}: {counts:?}"
            );
        }
    }
}

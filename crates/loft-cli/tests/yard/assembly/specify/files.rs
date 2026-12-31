//! What a read gives, in an Assembly's spec diff, of the files beside the document,
//! `spec/lint.yaml` and `spec/berth.yaml`: no node or decision tells of a change to them, so the
//! counts and the blast radius say nothing of it.

use serde_json::json;

use super::super::{approve, assembly, specified, specifying};
use crate::common::yard::files;

#[test]
fn an_assembly_s_spec_diff_gives_each_changed_file_by_its_path_and_how_it_changed() {
    let yard = specifying(files::with_a_lint_configuration());
    files::change(&yard);
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(assembly(&yard)["specDiff"]["files"], files::changed());
    approve(&yard, "spec");
    let pinned = &assembly(&yard)["specDiff"];
    assert_eq!(pinned["pinned"], true);
    assert_eq!(pinned["files"], files::changed());
}

#[test]
fn a_spec_diff_that_changes_only_a_file_does_not_read_as_no_change() {
    let yard = specifying(files::with_a_lint_configuration());
    yard.write("s1", &specified("view", "spec"), &[]);
    let diff = &assembly(&yard)["specDiff"];
    assert_eq!(diff["unchanged"], true, "the tree is its base's: {diff}");
    assert_eq!(diff["files"], json!([]));

    files::change(&yard);
    yard.write("s1", &specified("later", "again"), &[]);
    let diff = &assembly(&yard)["specDiff"];
    assert_eq!(diff["unchanged"], false, "{diff}");
    assert_eq!(diff["counts"], json!([]), "no node changed");
    assert_eq!(
        diff["blastRadius"],
        json!({"changed": [], "removed": [], "superseded": [], "retired": []})
    );
}

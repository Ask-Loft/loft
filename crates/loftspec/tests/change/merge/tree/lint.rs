//! The lint configuration in the tree merger beside the merge driver: where both sides hold
//! `spec/lint.yaml`, one merge of trees and one run of the driver give one answer.

use loftspec::change::merge::{MergeError, TreeMergeError, merge_file};
use loftspec::paths::LINT;

use super::{LINT_BASE, LINT_OURS, LINT_THEIRS, merged_lint};
use crate::common::text::path;

/// The merge driver's lint configuration for the same three versions, or its refusal as the tree
/// merger gives it: git hands the driver an empty file where base lacks the file.
fn by_the_merge_driver(
    base: Option<&str>,
    ours: &str,
    theirs: &str,
) -> Result<Vec<u8>, TreeMergeError> {
    let [base, ours, theirs] = [base.unwrap_or_default(), ours, theirs].map(str::as_bytes);
    merge_file(&path(LINT), base, ours, theirs)
        .map(|merged| merged.bytes)
        .map_err(refused)
}

/// The tree merger's refusal of the lint configuration for `error`.
fn refused(error: MergeError) -> TreeMergeError {
    TreeMergeError::Files(vec![(path(LINT), error)])
}

#[test]
fn a_lint_configuration_both_sides_added_one_of_them_empty_is_the_other_side_s_in_the_result() {
    for (ours, theirs) in [("", LINT_OURS), (LINT_OURS, "")] {
        let merged = merged_lint(None, ours, theirs).unwrap();
        assert_eq!(merged, LINT_OURS.as_bytes(), "{ours:?}, {theirs:?}");
    }
}

#[test]
fn a_lint_configuration_both_sides_added_apart_neither_empty_refuses_the_merge() {
    let merged = merged_lint(None, LINT_OURS, LINT_THEIRS);
    assert_eq!(merged, Err(refused(MergeError::BothChanged)));
}

#[test]
fn the_tree_merger_and_the_merge_driver_give_one_answer_for_a_lint_configuration() {
    let sides = ["", LINT_BASE, LINT_OURS, LINT_THEIRS];
    for base in [None, Some(""), Some(LINT_BASE)] {
        for ours in sides {
            for theirs in sides {
                assert_eq!(
                    merged_lint(base, ours, theirs),
                    by_the_merge_driver(base, ours, theirs),
                    "{base:?}, {ours:?}, {theirs:?}"
                );
            }
        }
    }
}

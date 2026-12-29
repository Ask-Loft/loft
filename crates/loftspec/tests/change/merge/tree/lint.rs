//! The lint configuration in the tree merger beside the merge driver: where both sides hold
//! `spec/lint.yaml`, one merge of trees and one run of the driver give one answer.

use loftspec::change::merge::{TreeMergeError, merge_file, merge_tree};
use loftspec::paths::LINT;

use super::{LINT_BASE, LINT_OURS, LINT_THEIRS};
use crate::common::text::{files, linted, path, text};

/// A merged lint configuration, or its refusal as the tree merger gives it.
type Answer = Result<String, TreeMergeError>;

/// The tree merger's answer for the small document's tree with `base`, none for a base without
/// the file, and with `ours` and `theirs`.
fn by_the_tree_merger(base: Option<&str>, ours: &str, theirs: &str) -> Answer {
    let [base, ours, theirs] = [base, Some(ours), Some(theirs)].map(|lint| linted(&files(), lint));
    let merged = merge_tree(&base, &ours, &theirs)?;
    Ok(text(&merged.files, LINT))
}

/// The merge driver's answer for the same three versions: git hands it an empty file where base
/// lacks the file.
fn by_the_merge_driver(base: Option<&str>, ours: &str, theirs: &str) -> Answer {
    let [base, ours, theirs] = [base.unwrap_or_default(), ours, theirs].map(str::as_bytes);
    let merged = merge_file(&path(LINT), base, ours, theirs)
        .map_err(|error| TreeMergeError::Files(vec![(path(LINT), error)]))?;
    Ok(String::from_utf8(merged.bytes).unwrap())
}

#[test]
fn a_lint_configuration_both_sides_added_one_of_them_empty_is_the_other_side_s_in_the_result() {
    for (ours, theirs) in [("", LINT_OURS), (LINT_OURS, "")] {
        let merged = by_the_tree_merger(None, ours, theirs);
        assert_eq!(merged.as_deref(), Ok(LINT_OURS), "{ours:?}, {theirs:?}");
    }
}

#[test]
fn the_tree_merger_and_the_merge_driver_give_one_answer_for_a_lint_configuration() {
    let sides = ["", LINT_BASE, LINT_OURS, LINT_THEIRS];
    for base in [None, Some(""), Some(LINT_BASE)] {
        for ours in sides {
            for theirs in sides {
                assert_eq!(
                    by_the_tree_merger(base, ours, theirs),
                    by_the_merge_driver(base, ours, theirs),
                    "{base:?}, {ours:?}, {theirs:?}"
                );
            }
        }
    }
}

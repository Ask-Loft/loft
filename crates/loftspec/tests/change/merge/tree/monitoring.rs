//! The monitoring declaration in the tree merger: `spec/berth.yaml` merges as one value, whether a
//! side added it, changed it or removed it.

use loftspec::change::merge::{MergeError, TreeMergeError, merge_file, merge_tree};
use loftspec::codec;
use loftspec::paths::{LINT, MONITORING};

use super::EDIT;
use crate::common::merge::tree::{edited, two_features};
use crate::common::text::{DECLARATION, declared, files, linted, path, text};

const BASE: Option<&str> = Some(DECLARATION);
const OURS: Option<&str> = Some("sources:\n  - name: shelf\nevents:\n  - name: checkout\n");
const THEIRS: Option<&str> = Some("sources:\n  - name: shop\nevents:\n  - name: search\n");

/// The declaration of the merge of the small document's tree with the declarations of base, ours
/// and theirs; none for a tree without the file.
fn merged(sides: [Option<&str>; 3]) -> Result<Option<String>, TreeMergeError> {
    let [base, ours, theirs] = sides.map(|side| declared(&files(), side));
    let merged = merge_tree(&base, &ours, &theirs)?;
    let held = merged.files.contains_key(&path(MONITORING));
    Ok(held.then(|| text(&merged.files, MONITORING)))
}

/// The refusal of a merge whose sides changed each of `files` apart.
fn apart(files: &[&str]) -> TreeMergeError {
    let refused = files
        .iter()
        .map(|file| (path(file), MergeError::BothChanged));
    TreeMergeError::Files(refused.collect())
}

#[test]
fn a_declaration_one_side_added_changed_or_removed_is_as_that_side_left_it() {
    for (base, left) in [(None, OURS), (BASE, OURS), (BASE, None)] {
        let expected = left.map(str::to_owned);
        assert_eq!(merged([base, left, base]).as_ref(), Ok(&expected));
        assert_eq!(merged([base, base, left]).as_ref(), Ok(&expected));
    }
}

#[test]
fn a_declaration_both_sides_added_or_changed_alike_is_those_contents() {
    for base in [None, BASE] {
        assert_eq!(merged([base, OURS, OURS]), Ok(OURS.map(str::to_owned)));
    }
}

#[test]
fn a_declaration_the_sides_left_apart_refuses_the_merge_naming_the_file() {
    for sides in [
        [BASE, OURS, THEIRS],
        [None, OURS, THEIRS],
        [BASE, None, THEIRS],
        [BASE, OURS, None],
    ] {
        let refused = merged(sides).unwrap_err();
        assert_eq!(refused, apart(&[MONITORING]), "{sides:?}");
        assert!(refused.to_string().contains("spec/berth.yaml"), "{refused}");
    }
}

#[test]
fn two_declarations_added_apart_one_of_them_empty_are_refused_by_both_mergers() {
    // An empty declaration does not read, so neither merger takes the other side's for it.
    for (ours, theirs) in [("", DECLARATION), (DECLARATION, "")] {
        let whole = merged([None, Some(ours), Some(theirs)]);
        assert!(
            matches!(whole, Err(TreeMergeError::Unreadable(_))),
            "{whole:?}"
        );
        let file = merge_file(&path(MONITORING), b"", ours.as_bytes(), theirs.as_bytes());
        assert!(matches!(file, Err(MergeError::Unreadable(_))), "{file:?}");
    }
}

#[test]
fn a_refusal_names_every_file_the_sides_left_apart() {
    let sides = [("SH-001", BASE), ("SH-002", OURS), ("SH-003", THEIRS)];
    let [base, ours, theirs] = sides.map(|(rule, declaration)| {
        let lint = format!("rules:\n  - rule: {rule}\n    enabled: false\n");
        declared(&linted(&files(), Some(&lint)), declaration)
    });
    let refused = merge_tree(&base, &ours, &theirs).unwrap_err();
    assert_eq!(refused, apart(&[MONITORING, LINT]));
    assert_eq!(
        refused.to_string(),
        "both sides changed spec/berth.yaml to different contents; \
         both sides changed spec/lint.yaml to different contents"
    );
}

#[test]
fn a_declaration_one_side_changed_merges_beside_a_record_the_other_changed() {
    let base = two_features();
    let ours = declared(&codec::write(&base), OURS);
    let theirs = declared(&codec::write(&edited(&base, EDIT)), BASE);
    let base = declared(&codec::write(&base), BASE);
    let merged = merge_tree(&base, &ours, &theirs).unwrap();
    assert_eq!(Some(text(&merged.files, MONITORING).as_str()), OURS);
    assert_eq!(merged.document, codec::read(&theirs).unwrap());
}

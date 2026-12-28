//! The monitoring declaration in a publish: the lock pins its text, or that the tree has none, and
//! neither the formatter nor a publish writes the file.

use loftspec::change::fmt::format;
use loftspec::change::publish::{Lock, Publication, ReadTree, Root, Unverified, verify};
use loftspec::codec::Files;
use loftspec::model::hash::StateView;
use loftspec::paths::{LABELS, MONITORING, SpecPath};

use super::{DECLARED, EXAMPLE, LINT, example_with};
use crate::common::publishing::publish_after;
use crate::common::text::{FEATURE, declared, edited, files, linted, path, replaced};

/// The lock and the tree of a first publish of the small document with the declaration
/// `monitoring`.
fn published(monitoring: Option<&str>) -> (Lock, Files) {
    let (publication, tree) = publish_after(&declared(&files(), monitoring), None);
    (lock(publication), tree)
}

#[track_caller]
fn lock(publication: Publication) -> Lock {
    match publication {
        Publication::Published { lock, .. } => lock,
        other => panic!("the tree is published: {other:?}"),
    }
}

/// Asserts that a lock made with the declaration `pinned` verifies the published tree, and that
/// it fails on the state root once the tree's declaration is `now`.
#[track_caller]
fn fails_once(pinned: Option<&str>, now: Option<&str>) {
    let (lock, tree) = published(pinned);
    let verified = |files: &Files| verify(&ReadTree::read(files).unwrap(), &lock);
    assert!(verified(&tree).is_ok());
    let failed = verified(&declared(&tree, now));
    let state = matches!(
        failed,
        Err(Unverified::Mismatch {
            root: Root::State,
            ..
        })
    );
    assert!(state, "{failed:?}");
}

#[test]
fn a_declaration_changed_after_the_publish_makes_its_lock_fail_verification() {
    fails_once(Some(DECLARED), Some(EXAMPLE));
}

#[test]
fn a_declaration_removed_after_the_publish_makes_its_lock_fail_verification() {
    fails_once(Some(DECLARED), None);
}

#[test]
fn a_declaration_added_to_a_published_tree_makes_its_lock_fail_verification() {
    fails_once(None, Some(DECLARED));
}

#[test]
fn a_tree_whose_declaration_alone_changed_is_published_again_under_the_next_sequence() {
    let (first, tree) = published(Some(DECLARED));
    let (again, _) = publish_after(&tree, Some(&first));
    assert_eq!(again, Publication::Unchanged(first.clone()));
    for changed in [Some(EXAMPLE), None] {
        let (publication, _) = publish_after(&declared(&tree, changed), Some(&first));
        let next = lock(publication);
        assert_eq!(
            next.publish_sequence.get(),
            first.publish_sequence.get() + 1
        );
        assert_ne!(next.state_root, first.state_root);
        assert_eq!(next.content_root, first.content_root);
        assert_eq!(next.binding_root, first.binding_root);
    }
}

#[test]
fn the_lock_of_a_tree_with_a_declaration_alone_names_no_state_view() {
    let (alone, _) = published(Some(DECLARED));
    assert_eq!(alone.state_view, StateView::One);
    let text = String::from_utf8(alone.to_bytes()).unwrap();
    assert!(!text.contains("stateView"), "{text}");
    let both = linted(&declared(&files(), Some(DECLARED)), Some(LINT));
    let (publication, _) = publish_after(&both, None);
    assert_eq!(lock(publication).state_view, StateView::Two);
}

/// The example laid out as the writer would not write it, listing the label `RQ-9` as a value.
fn as_its_author_laid_it_out() -> String {
    example_with("- name: shelf-worker\n", "- name: \"shelf-worker\"\n").replacen(
        "- lists/shared\n",
        "- \"RQ-9\"\n",
        1,
    )
}

#[test]
fn the_formatter_leaves_a_declaration_as_its_author_laid_it_out() {
    let text = as_its_author_laid_it_out();
    let unformatted = edited(FEATURE, "slug: keys\n", "slug: \"keys\"\n");
    let formatted = format(&declared(&unformatted, Some(&text))).unwrap();
    let changed: Vec<&SpecPath> = formatted.changed.keys().collect();
    assert_eq!(changed, [&path(FEATURE)]);
}

#[test]
fn a_publish_that_rewrites_a_withdrawn_label_leaves_a_declaration_as_it_is() {
    let text = as_its_author_laid_it_out();
    let name = "Every node record carries a `key` field";
    let cited = edited(FEATURE, name, &format!("{name}, as RQ-9 says"));
    let withdrawn = "      - RQ-1\n    withdrawn:\n      - RQ-9\n";
    let tree = replaced(&cited, LABELS, "      - RQ-1\n", withdrawn);
    let (publication, after) = publish_after(&declared(&tree, Some(&text)), None);
    let Publication::Published {
        lock,
        files: written,
        rewritten,
        ..
    } = publication
    else {
        panic!("the tree is published");
    };
    assert_eq!(rewritten.len(), 1);
    assert!(!written.contains_key(&path(MONITORING)));
    assert_eq!(after[&path(MONITORING)], text.as_bytes());
    assert!(verify(&ReadTree::read(&after).unwrap(), &lock).is_ok());
}

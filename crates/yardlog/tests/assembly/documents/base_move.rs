//! What a move of an Assembly's base touches, measured against what the Assembly holds to: the
//! files its branch changes, the nodes its spec diff adds, changes or removes, those its answer to
//! the intent names, and those that stand at the base's tip as the main's approved spec diff has
//! them; for a main awaiting a sub-assembly's part, every node but those.

use std::collections::BTreeSet;

use yardlog::Key;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::standing::behind::{HeldTo, MovedNode, touches};

/// A Feature, a Requirement of it and a criterion of that Requirement, and a criterion elsewhere.
const FEATURE: &str = "00000000-0000-4000-8000-000000000010";
const REQUIREMENT: &str = "00000000-0000-4000-8000-000000000011";
const CRITERION: &str = "00000000-0000-4000-8000-000000000012";
const ELSEWHERE: &str = "00000000-0000-4000-8000-000000000020";

fn key(text: &str) -> Key {
    Key::parse(text).unwrap()
}

fn keys(texts: &[&str]) -> BTreeSet<Key> {
    texts.iter().map(|text| key(text)).collect()
}

/// The criterion [`CRITERION`] changed by the move, beneath its Requirement and Feature.
fn criterion() -> MovedNode {
    MovedNode {
        key: key(CRITERION),
        kind: "criterion".to_owned(),
        name: "A book appears on the shelf.".to_owned(),
        touch: Touch::Changed,
        above: vec![key(REQUIREMENT), key(FEATURE)],
    }
}

/// What an Assembly whose branch changes `src/shelf.rs` holds to, with a spec diff of `diff` and
/// an answer that names `named`.
fn held(diff: &[&str], named: &[&str]) -> HeldTo {
    HeldTo {
        files: ["src/shelf.rs".to_owned()].into(),
        diff: Some(keys(diff)),
        named: keys(named),
        as_approved: BTreeSet::new(),
        every_node: false,
    }
}

#[test]
fn a_move_that_changes_a_file_outside_spec_that_the_branch_changes_touches_the_assembly() {
    let touched = touches(["src/shelf.rs", "README.md"], &[], &held(&[], &[]));
    assert!(touched.any());
    assert_eq!(touched.files, ["src/shelf.rs".to_owned()].into());
}

#[test]
fn a_file_under_spec_counts_only_by_the_nodes_it_holds() {
    let mut branch = held(&[ELSEWHERE], &[]);
    branch.files.insert("spec/products/shelf.yaml".to_owned());
    let touched = touches(["spec/products/shelf.yaml"], &[criterion()], &branch);
    assert!(!touched.any(), "{touched:?}");
    let by_its_node = touches(
        ["spec/products/shelf.yaml"],
        &[criterion()],
        &held(&[CRITERION], &[]),
    );
    assert_eq!(by_its_node.files, BTreeSet::new());
    assert_eq!(by_its_node.nodes, keys(&[CRITERION]));
}

#[test]
fn a_move_that_changes_a_node_the_spec_diff_adds_changes_or_removes_touches_the_assembly() {
    let touched = touches([], &[criterion()], &held(&[CRITERION], &[]));
    assert_eq!(touched.nodes, keys(&[CRITERION]));
    assert!(touched.any());
}

#[test]
fn a_move_that_changes_a_node_beneath_a_node_the_answer_names_touches_the_assembly() {
    let touched = touches([], &[criterion()], &held(&[ELSEWHERE], &[FEATURE]));
    assert_eq!(touched.nodes, keys(&[CRITERION]));
    let named_itself = touches([], &[criterion()], &held(&[ELSEWHERE], &[CRITERION]));
    assert_eq!(named_itself.nodes, keys(&[CRITERION]));
}

#[test]
fn a_node_the_move_brings_in_as_the_main_s_approved_spec_diff_has_it_touches_nothing() {
    let mut main = held(&[CRITERION], &[FEATURE]);
    main.as_approved = keys(&[CRITERION]);
    let touched = touches([], &[criterion()], &main);
    assert!(!touched.any(), "{touched:?}");
}

#[test]
fn a_move_that_changes_neither_touches_nothing() {
    let touched = touches(["src/lend.rs"], &[criterion()], &held(&[ELSEWHERE], &[]));
    assert!(!touched.any(), "{touched:?}");
}

#[test]
fn a_main_awaiting_a_part_is_touched_by_any_node_but_one_its_approved_spec_diff_has_as_it_stands() {
    let mut main = held(&[ELSEWHERE], &[]);
    main.every_node = true;
    let touched = touches(["src/lend.rs"], &[criterion()], &main);
    assert_eq!(touched.nodes, keys(&[CRITERION]));
    main.as_approved = keys(&[CRITERION]);
    let as_approved = touches(["src/lend.rs"], &[criterion()], &main);
    assert!(!as_approved.any(), "{as_approved:?}");
}

#[test]
fn before_the_assembly_has_a_spec_diff_only_the_files_count() {
    let mut unspecified = held(&[], &[FEATURE]);
    unspecified.diff = None;
    let touched = touches(["src/shelf.rs"], &[criterion()], &unspecified);
    assert_eq!(touched.files, ["src/shelf.rs".to_owned()].into());
    assert_eq!(touched.nodes, BTreeSet::new());
}

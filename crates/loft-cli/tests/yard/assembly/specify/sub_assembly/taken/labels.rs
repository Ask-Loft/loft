//! The labels a part carries: each node of the part takes the label binding the main's `spec/` gives
//! it, or keeps the base's where the main's gives it none, so that two nodes of the part may trade
//! labels; and a part whose label another node holds, live, as an alias or departed, whether of
//! the base or of the part, is refused, naming both and saying which, changing no file.

use std::fs;

use serde_json::json;

use super::super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, IN_ORDER, SERVED, SHARE_A_LIST, TWICE, keep_a_shelf,
    main_three_ways, main_with, share_it, sub_started, viewed, write_in,
};
use super::{part, refused};
use crate::common::Scratch;
use crate::common::yard::Yard;

/// The label `spec/labels.yaml` under `scratch` gives `key`.
fn label_of(scratch: &Scratch, key: &str) -> String {
    let text = fs::read_to_string(scratch.file("labels.yaml")).unwrap();
    let at = text.find(&format!("- key: {key}\n")).unwrap();
    let line = text[at..].lines().nth(1).unwrap();
    line.trim().strip_prefix("label: ").unwrap().to_owned()
}

/// Gives [`ADDED`] the label of [`IN_ORDER`], and [`IN_ORDER`] that of [`ADDED`].
fn labels_traded(scratch: &Scratch) {
    let (added, in_order) = (label_of(scratch, ADDED), label_of(scratch, IN_ORDER));
    let labeled = |key: &str, label: &str| format!("{key}\n    label: {label}\n");
    let file = scratch.file("labels.yaml");
    let text = (fs::read_to_string(&file).unwrap())
        .replace(&labeled(ADDED, &added), &labeled(ADDED, &in_order))
        .replace(&labeled(IN_ORDER, &in_order), &labeled(IN_ORDER, &added));
    fs::write(&file, text).unwrap();
}

/// Writes `with` in place of the binding `spec/labels.yaml` under `scratch` gives `key`, and
/// formats the tree.
fn rebound(scratch: &Scratch, key: &str, with: &str) {
    let bound = format!("  - key: {key}\n    label: {}\n", label_of(scratch, key));
    let file = scratch.file("labels.yaml");
    let text = fs::read_to_string(&file).unwrap().replacen(&bound, with, 1);
    fs::write(&file, text).unwrap();
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

/// [`main_three_ways`] whose main's tree `labeled` also changes.
fn main_labeled(labeled: impl Fn(&Scratch)) -> Yard {
    let change = |scratch: &Scratch| {
        keep_a_shelf(scratch);
        share_it(scratch);
        labeled(scratch);
    };
    main_with(
        change,
        (&[ADD_A_BOOK], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK], &[SERVED]),
    )
}

/// A node the Reading List does not hold, whose departed label a base may keep.
const GONE: &str = "00000000-0000-4000-8000-0000000000d0";

#[test]
fn a_label_the_base_gives_a_node_of_the_part_that_the_main_leaves_unlabeled_is_kept() {
    // The main's approved spec diff was pinned before a publish gave Added its label.
    let yard = main_labeled(|scratch| rebound(scratch, ADDED, ""));
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let based = Scratch::with_reading_list();
    assert_eq!(label_of(&sub, ADDED), label_of(&based, ADDED));
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

#[test]
fn a_part_whose_label_the_base_gives_another_node_is_refused_naming_both() {
    let yard = main_three_ways();
    let added = label_of(&yard.scratch, ADDED);
    let (sub, git) = sub_started(&yard, labels_traded);
    let label = format!("the label {added},");
    refused(&yard, &git, &sub, &[ADDED, &label, IN_ORDER]);
}

#[test]
fn a_part_whose_label_the_base_gives_another_node_as_an_alias_is_refused_naming_both() {
    let yard = main_three_ways();
    let added = label_of(&yard.scratch, ADDED);
    // The base gives Added no label, and In order Added's as an alias.
    let aliased = |scratch: &Scratch| {
        let in_order = label_of(scratch, IN_ORDER);
        rebound(scratch, ADDED, "");
        let alias = format!("    aliases:\n      - {added}\n");
        let with = format!("  - key: {IN_ORDER}\n    label: {in_order}\n{alias}");
        rebound(scratch, IN_ORDER, &with);
    };
    let (sub, git) = sub_started(&yard, aliased);
    let label = format!("the label {added},");
    refused(
        &yard,
        &git,
        &sub,
        &[ADDED, &label, "the base gives", IN_ORDER],
    );
}

#[test]
fn a_part_whose_label_the_base_keeps_for_a_removed_node_is_refused_naming_both() {
    let yard = main_three_ways();
    let added = label_of(&yard.scratch, ADDED);
    // The base gives Added no label, and keeps Added's as the departed label of a removed node.
    let departed = format!("  - key: {GONE}\n    label: {added}\n    departed: true\n");
    let (sub, git) = sub_started(&yard, |scratch| rebound(scratch, ADDED, &departed));
    let label = format!("the label {added},");
    refused(&yard, &git, &sub, &[ADDED, &label, "the base gives", GONE]);
}

#[test]
fn a_label_the_main_gives_two_nodes_of_the_part_is_refused_saying_the_part_gives_it_twice() {
    let yard = main_labeled(|scratch| {
        let added = label_of(scratch, ADDED);
        let twice =
            format!("  - key: {ADDED}\n    label: {added}\n  - key: {TWICE}\n    label: {added}\n");
        rebound(scratch, ADDED, &twice);
    });
    let added = label_of(&yard.scratch, ADDED);
    let (sub, git) = sub_started(&yard, |_| {});
    let label = format!("the label {added},");
    let words = [TWICE, &label, "which the part also gives", ADDED];
    refused(&yard, &git, &sub, &words);
}

/// Changes the words of [`IN_ORDER`], so that the main's spec diff, and with it the part, holds it.
fn in_order_changed(scratch: &Scratch) {
    scratch.edit(
        ADD_A_BOOK_FILE,
        "Books list in the order they were added.",
        "Books list in the order they were added, the newest last.",
    );
}

#[test]
fn two_nodes_of_the_part_that_trade_labels_in_the_main_are_written_with_the_traded_labels() {
    let yard = main_labeled(|scratch| {
        in_order_changed(scratch);
        labels_traded(scratch);
    });
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let based = Scratch::with_reading_list();
    assert_eq!(label_of(&sub, ADDED), label_of(&based, IN_ORDER));
    assert_eq!(label_of(&sub, IN_ORDER), label_of(&based, ADDED));
}

#[test]
fn a_label_the_base_gives_a_node_of_the_part_that_the_main_leaves_unlabeled_is_held_to_the_same_rule()
 {
    let in_order = label_of(&Scratch::with_reading_list(), IN_ORDER);
    // The main gives Added the label the base gives In order, and leaves In order unlabeled, so
    // that In order keeps the base's label, which Added then holds.
    let yard = main_labeled(|scratch| {
        in_order_changed(scratch);
        rebound(scratch, IN_ORDER, "");
        let taken = format!("  - key: {ADDED}\n    label: {in_order}\n");
        rebound(scratch, ADDED, &taken);
    });
    let (sub, git) = sub_started(&yard, |_| {});
    let label = format!("the label {in_order},");
    let words = [IN_ORDER, &label, "which the part also gives", ADDED];
    refused(&yard, &git, &sub, &words);
}

#[test]
fn a_label_withdrawn_from_a_node_and_live_on_a_node_of_the_part_is_no_clash() {
    let yard = main_three_ways();
    let added = label_of(&yard.scratch, ADDED);
    // The base gives Added no label, and keeps Added's as withdrawn from In order, outside the part.
    let withdrawn = |scratch: &Scratch| {
        let in_order = label_of(scratch, IN_ORDER);
        rebound(scratch, ADDED, "");
        let with = format!(
            "  - key: {IN_ORDER}\n    label: {in_order}\n    withdrawn:\n      - {added}\n"
        );
        rebound(scratch, IN_ORDER, &with);
    };
    let (sub, git) = sub_started(&yard, withdrawn);
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    assert_eq!(label_of(&sub, ADDED), added);
}

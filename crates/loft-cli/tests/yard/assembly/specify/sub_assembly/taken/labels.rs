//! The labels a part carries: each node of the part takes the label binding the main's `spec/` gives
//! it, or keeps the base's where the main's gives it none, and a part whose label the base gives
//! another node is refused, naming both, changing no file.

use std::fs;

use serde_json::json;

use super::super::{
    ADD_A_BOOK, ADDED, IN_ORDER, SERVED, SHARE_A_LIST, keep_a_shelf, main_three_ways, main_with,
    share_it, sub_started, viewed, write_in,
};
use super::{part, refused};
use crate::common::Scratch;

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

#[test]
fn a_label_the_base_gives_a_node_of_the_part_that_the_main_leaves_unlabeled_is_kept() {
    // The main's approved spec diff was pinned before a publish gave Added its label.
    let change = |scratch: &Scratch| {
        keep_a_shelf(scratch);
        share_it(scratch);
        let label = label_of(scratch, ADDED);
        let file = scratch.file("labels.yaml");
        let bound = format!("  - key: {ADDED}\n    label: {label}\n");
        let text = fs::read_to_string(&file).unwrap().replace(&bound, "");
        fs::write(&file, text).unwrap();
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK], &[SERVED]),
    );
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

//! A node that the main's spec diff moves out of a node the part removes: the removal takes only
//! the removed node, and the moved one stands at its place in the main's `spec/` with what it
//! holds, written as the spec diff has it where it changed, and as the base holds it where it only
//! moved, under a node the base holds or one the part adds.

use std::fs;

use serde_json::json;

use super::super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, SERVED, SHARE_A_LIST, at_once, main_with, share_it,
    sub_started, viewed, write_in,
};
use super::{named, part};
use crate::common::Scratch;

/// The Feature Group Shelf, which holds Add a book and Remove a book.
const SHELF: &str = "00000000-0000-4000-8000-000000000014";
/// The Feature Remove a book, which the spec diff removes, and its file.
const REMOVE_A_BOOK: &str = "00000000-0000-4000-8000-00000000001f";
const REMOVE_A_BOOK_FILE: &str = "products/reading-list/shelf/remove-a-book.yaml";
/// The Requirement of Remove a book that the spec diff removes with it, and its criterion.
const ABSENT: &str = "00000000-0000-4000-8000-00000000002e";
const REPORTED: &str = "00000000-0000-4000-8000-00000000002f";
/// The Requirement of Remove a book that the spec diff moves, and its criterion.
const GONE: &str = "00000000-0000-4000-8000-000000000030";
const NO_LONGER: &str = "00000000-0000-4000-8000-000000000031";
/// The Feature of Shelf that the spec diff adds in place of Remove a book, and its file.
const KEPT: &str = "00000000-0000-4000-8000-0000000000e1";
const KEPT_FILE: &str = "products/reading-list/shelf/keep-a-removed-book.yaml";

/// Where the spec diff moves [`GONE`]: under Add a book, or under [`KEPT`], which it adds.
#[derive(Clone, Copy)]
enum Under {
    AddABook,
    Kept,
}

impl Under {
    fn file(self) -> &'static str {
        match self {
            Self::AddABook => ADD_A_BOOK_FILE,
            Self::Kept => KEPT_FILE,
        }
    }
}

/// Removes Remove a book and moves its Requirement [`GONE`], with its criterion, `under` a Feature,
/// stated as `statement`, beside [`at_once`] and [`share_it`].
fn gone_moved(scratch: &Scratch, statement: &str, under: Under) {
    at_once(scratch);
    share_it(scratch);
    fs::remove_file(scratch.file(REMOVE_A_BOOK_FILE)).unwrap();
    scratch.edit(ADD_A_BOOK_FILE, &format!("  - {REMOVE_A_BOOK}\n"), "");
    let moved = format!(
        "  - key: {GONE}\n    statement:\n      text: \"{statement}\"\n    criteria:\n      - key: \
         {NO_LONGER}\n        name: \"A removed book no longer lists.\"\n"
    );
    let listed = match under {
        Under::AddABook => {
            let before = "qualityAttributes:\n";
            scratch.edit(ADD_A_BOOK_FILE, before, &format!("{moved}{before}"));
            String::new()
        }
        Under::Kept => {
            let feature = format!(
                "key: {KEPT}\nslug: keep-a-removed-book\nname: \"Keep a removed book\"\n\
                 requirements:\n{moved}"
            );
            fs::write(scratch.file(KEPT_FILE), feature).unwrap();
            format!("      - {KEPT}\n")
        }
    };
    let removed = format!("      - {REMOVE_A_BOOK}\n");
    scratch.edit("products/reading-list/product.yaml", &removed, &listed);
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

/// The part of Keep a shelf, Shelf with all beneath it, of a main whose spec diff [`gone_moved`]
/// makes with `statement` and `under`, taken onto a sub-assembly's tree: the tree, once the command
/// exited 0 and the tree's `spec-change` view holds the part, and the command's result.
fn taken_with(statement: &str, under: Under) -> (Scratch, serde_json::Value) {
    let yard = main_with(
        |scratch| gone_moved(scratch, statement, under),
        (&[SHELF], &[SHARE_A_LIST]),
        (&[SHELF], &[SERVED]),
    );
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
    let removed = [
        (REMOVE_A_BOOK, "feature"),
        (ABSENT, "requirement"),
        (REPORTED, "criterion"),
    ];
    let removed = removed.map(|(key, kind)| (key.to_owned(), kind.to_owned()));
    assert_eq!(named(&taken, "removed"), removed, "{taken}");
    assert!(!sub.file(REMOVE_A_BOOK_FILE).exists());
    let file = fs::read_to_string(sub.file(under.file())).unwrap();
    assert!(file.contains(GONE) && file.contains(NO_LONGER), "{file}");
    assert!(file.contains(&format!("text: \"{statement}\"")), "{file}");
    (sub, taken)
}

/// The keys and kinds of `nodes`, sorted as [`named`] gives them.
fn sorted(nodes: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut nodes: Vec<(String, String)> = (nodes.iter())
        .map(|(key, kind)| ((*key).to_owned(), (*kind).to_owned()))
        .collect();
    nodes.sort();
    nodes
}

#[test]
fn a_node_moved_and_changed_out_of_a_node_the_part_removes_keeps_the_nodes_beneath_it() {
    let (_, taken) = taken_with("Removed books are gone for good", Under::AddABook);
    let written = [
        (ADD_A_BOOK, "feature"),
        (ADDED, "criterion"),
        (GONE, "requirement"),
    ];
    assert_eq!(named(&taken, "written"), sorted(&written), "{taken}");
}

#[test]
fn a_node_only_moved_out_of_a_node_the_part_removes_stands_at_its_new_place_as_the_base_holds_it() {
    let (_, taken) = taken_with("Removed books are gone", Under::AddABook);
    let written = [(ADD_A_BOOK, "feature"), (ADDED, "criterion")];
    assert_eq!(named(&taken, "written"), sorted(&written), "{taken}");
}

#[test]
fn a_node_moved_out_of_a_node_the_part_removes_into_one_the_part_adds_stands_there() {
    let (_, taken) = taken_with("Removed books are gone", Under::Kept);
    let written = [
        (ADD_A_BOOK, "feature"),
        (ADDED, "criterion"),
        (KEPT, "feature"),
    ];
    assert_eq!(named(&taken, "written"), sorted(&written), "{taken}");
}

//! What a move of the base touches, as a read of a main Assembly or of a sub-assembly of it gives
//! it: a node its spec diff changes touches it, and so does a file the branch changes, but a node
//! the move brings in as the main's approved spec diff has it touches neither the main nor a
//! sub-assembly; a move that changes neither touches nothing, and before the Assembly has a spec
//! diff only the files count.

use serde_json::json;

use software_plant::GitScenario;
use software_plant::git::Made;

use super::super::{ADD_A_BOOK_FILE, ADDED, at_once, main_planned, read, viewed, write_in};
use super::{ABSENT, ABSENT_FILE, MOVED, TIP, behind_in, entry, made, main_reading, moved_base};
use crate::common::Scratch;
use crate::common::yard::Yard;

/// The move of the base that changes Add a book's file and, in a commit of its own, `files`.
fn moved(files: &[&str]) -> [Made; 2] {
    [
        made(MOVED, "Shelve", &[&format!("spec/{ADD_A_BOOK_FILE}")]),
        made(TIP, "Lend", files),
    ]
}

/// Changes the criterion [`ADDED`] otherwise than the main's approved spec diff does.
fn sorted(scratch: &Scratch) {
    scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf.",
        "appears on the shelf, sorted.",
    );
}

/// A read of the main of `yard` after a move of its base that changes `src/lend.rs` and leaves
/// `spec/` at its tip as `tip` leaves the Reading List.
fn main_read(yard: &Yard, tip: impl Fn(&Scratch)) -> serde_json::Value {
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    let moved = moved(&["src/lend.rs"]);
    let git = moved_base(main_reading(yard), &moved, (&based, &tipped));
    read(yard, &git, &yard.scratch)
}

#[test]
fn a_move_that_changes_a_node_the_spec_diff_changes_touches_the_assembly() {
    let yard = main_planned();
    let read = main_read(&yard, sorted);
    let behind = behind_in(&read);
    let added = entry(behind, "nodes", ("key", ADDED));
    assert_eq!(added["touches"], true, "{behind}");
    assert_eq!(behind["touches"], true);
}

#[test]
fn a_node_the_move_brings_in_as_the_main_s_approved_spec_diff_has_it_touches_nothing_of_the_main() {
    let yard = main_planned();
    let read = main_read(&yard, at_once);
    let behind = behind_in(&read);
    let added = entry(behind, "nodes", ("key", ADDED));
    assert_eq!(added["touches"], false, "{behind}");
    assert_eq!(behind["touches"], false, "{behind}");
}

#[test]
fn a_move_that_changes_neither_touches_nothing() {
    let yard = main_planned();
    let based = Scratch::with_reading_list();
    let tipped = Scratch::with_reading_list();
    tipped.edit(ABSENT_FILE, "changes nothing.", "changes nothing at all.");
    let moved = [made(
        TIP,
        "Absent books",
        &[&format!("spec/{ABSENT_FILE}"), "src/lend.rs"],
    )];
    let git = moved_base(main_reading(&yard), &moved, (&based, &tipped));
    let read = read(&yard, &git, &yard.scratch);
    let behind = behind_in(&read);
    assert_eq!(entry(behind, "nodes", ("key", ABSENT))["touches"], false);
    assert_eq!(behind["touches"], false, "{behind}");
}

/// The sub-assembly Keep a shelf of `yard`'s main, started in a worktree cut from the base, its
/// tree changed by `change`, and git as that worktree sees it as it reads after a move of its base
/// that changes `src/shelf.rs`, which the branch changes too, and leaves `spec/` at the tip as
/// `tip` leaves the Reading List.
fn sub_moved(
    yard: &Yard,
    change: impl Fn(&Scratch),
    tip: impl Fn(&Scratch),
) -> (Scratch, GitScenario) {
    let (sub, git) = super::super::sub_started(yard, |_| {});
    change(&sub);
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    let git = moved_base(git, &moved(&["src/shelf.rs"]), (&based, &tipped));
    (sub, git)
}

#[test]
fn a_node_the_move_brings_in_as_the_main_s_approved_spec_diff_has_it_touches_no_sub_assembly() {
    let yard = main_planned();
    let (sub, git) = sub_moved(&yard, at_once, at_once);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}));
    let read = read(&yard, &git, &sub);
    let behind = behind_in(&read);
    // The sub-assembly's spec diff changes the criterion, as the main's approved one does.
    let added = entry(behind, "nodes", ("key", ADDED));
    assert_eq!(added["touches"], false, "{behind}");
    assert_eq!(
        entry(behind, "files", ("path", "src/shelf.rs"))["touches"],
        true
    );
}

#[test]
fn before_the_assembly_has_a_spec_diff_only_the_files_count() {
    let yard = main_planned();
    let (sub, git) = sub_moved(&yard, |_| {}, sorted);
    let read = read(&yard, &git, &sub);
    assert_eq!(read["yardLog"]["assembly"]["station"], "specify", "{read}");
    let behind = behind_in(&read);
    // The criterion lies beneath the Feature the main's answer names under its aim.
    assert_eq!(
        entry(behind, "nodes", ("key", ADDED))["touches"],
        false,
        "{behind}"
    );
    assert_eq!(
        entry(behind, "files", ("path", "src/shelf.rs"))["touches"],
        true
    );
    assert_eq!(behind["touches"], true);
}

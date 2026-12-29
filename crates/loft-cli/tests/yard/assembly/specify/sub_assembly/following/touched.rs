//! What a move of the base touches, as a read of a main Assembly or of a sub-assembly of it gives
//! it: a node its spec diff changes touches it, and so does a file the branch changes, but a node
//! the move brings in as the main's approved spec diff has it touches neither the main nor a
//! sub-assembly; a move that changes neither touches nothing, and before the Assembly has a spec
//! diff only the files count. While a sub-assembly of a main's split has not passed its gate spec
//! approved, a move that changes any node otherwise than the main's approved spec diff has it
//! touches the main, since a rebase onto it would leave the approved state on no commit.

use serde_json::Value;
use software_plant::GitScenario;
use software_plant::git::Made;

use super::super::{
    ADD_A_BOOK_FILE, ADDED, SUB, at_once, main_planned, read, sub_started, viewed, write_in,
};
use super::{
    ABSENT, ABSENT_FILE, MOVED, TIP, behind_in, dropped, entry, made, main_reading,
    main_reading_beside, moved_base, parts_dropped,
};
use crate::common::Scratch;
use crate::common::yard::Yard;
use crate::yard::assembly::SERVED;

/// The move of the base that changes Add a book's file and, in a commit of its own, `files`.
fn moved(files: &[&str]) -> [Made; 2] {
    [
        made(MOVED, "Shelve", &[&format!("spec/{ADD_A_BOOK_FILE}")]),
        made(TIP, "Lend", files),
    ]
}

/// Changes the criterion [`ADDED`] otherwise than the main's approved spec diff does.
pub(super) fn sorted(scratch: &Scratch) {
    scratch.edit(
        ADD_A_BOOK_FILE,
        "appears on the shelf.",
        "appears on the shelf, sorted.",
    );
}

/// A read of the main of `yard` after a move of its base that changes `src/lend.rs` and leaves
/// `spec/` at its tip as `tip` leaves the Reading List.
fn main_read(yard: &Yard, tip: impl Fn(&Scratch)) -> Value {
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

/// A read of the main of `yard`, its worktree beside each of `others` on its branch, after a move
/// of its base that changes `src/lend.rs` and the criterion [`ABSENT`], which neither the main's
/// spec diff nor its answer names.
fn absent_moved(yard: &Yard, others: &[(&Scratch, &str)]) -> Value {
    let based = Scratch::with_reading_list();
    let tipped = Scratch::with_reading_list();
    tipped.edit(ABSENT_FILE, "changes nothing.", "changes nothing at all.");
    let moved = [made(
        TIP,
        "Absent books",
        &[&format!("spec/{ABSENT_FILE}"), "src/lend.rs"],
    )];
    let git = moved_base(main_reading_beside(yard, others), &moved, (&based, &tipped));
    read(yard, &git, &yard.scratch)
}

/// Whether the move a read of a main gives touches the main by the criterion [`ABSENT`].
fn by_absent(read: &Value) -> &Value {
    &entry(behind_in(read), "nodes", ("key", ABSENT))["touches"]
}

#[test]
fn a_move_that_changes_neither_touches_nothing() {
    let yard = main_planned();
    parts_dropped(&yard);
    let read = absent_moved(&yard, &[]);
    assert_eq!(by_absent(&read), false);
    assert_eq!(behind_in(&read)["touches"], false, "{read}");
}

#[test]
fn a_move_of_any_node_touches_a_main_while_a_sub_assembly_of_its_split_has_not_passed_spec_approved()
 {
    let yard = main_planned();
    assert_eq!(by_absent(&absent_moved(&yard, &[])), true, "none started");
    dropped(&yard, ("share", 2, SERVED));
    let (sub, git) = sub_started(&yard, |_| {});
    let beside = [(&sub, SUB)];
    assert_eq!(by_absent(&absent_moved(&yard, &beside)), true, "at Specify");
    assert_eq!(by_absent(&absent_moved(&yard, &[])), true, "not found");
    // Keep a shelf's view holds its part, which passes its gate spec approved.
    at_once(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"]["holds"], true, "{written}");
    let read = absent_moved(&yard, &beside);
    assert_eq!(by_absent(&read), false, "{read}");
    assert_eq!(behind_in(&read)["touches"], false, "{read}");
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
    assert_eq!(written["part"]["holds"], true, "{written}");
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

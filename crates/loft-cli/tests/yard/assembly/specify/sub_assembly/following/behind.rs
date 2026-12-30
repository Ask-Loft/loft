//! Where a main Assembly's branch stands against its base, as `loft yard read` gives it: the base
//! as git last fetched it, the commits from the branch's merge base with it to its tip, level
//! where there are none, and the files and spec nodes the move touches, read without a fetch.

use std::fs;

use serde_json::json;
use software_plant::git::{Made, UNSCRIPTED_FILE};

use super::super::{main_planned, read};
use super::{
    ABSENT_FILE, FETCHED, IN_ORDER, MERGE_BASE, MOVED, OWN, TIP, behind_in, entry, made,
    main_reading, moved_base, parts_dropped,
};
use crate::common::Scratch;
use crate::common::yard::Yard;

/// The Add a book Feature's file, from the top of the worktree.
const ADD_A_BOOK_PATH: &str = "spec/products/reading-list/shelf/add-a-book.yaml";

/// A main whose plan is approved, its sub-assemblies' tasks dropped, and git as its worktree sees
/// it as it reads, in which `origin/develop` holds `moved` since the branch left it, and `spec/`
/// at its tip is the Reading List as `tip` leaves it.
fn main_moved(moved: &[Made], tip: impl Fn(&Scratch)) -> (Yard, software_plant::GitScenario) {
    let yard = main_planned();
    parts_dropped(&yard);
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    let git = moved_base(main_reading(&yard), moved, (&based, &tipped));
    (yard, git)
}

#[test]
fn a_read_gives_the_commits_the_base_as_last_fetched_holds_since_the_branch_left_it() {
    let moved = [
        made(MOVED, "Lend books", &["src/lend.rs"]),
        made(TIP, "Give books", &["src/give.rs"]),
    ];
    let (yard, git) = main_moved(&moved, |_| {});
    let read = read(&yard, &git, &yard.scratch);
    let behind = behind_in(&read);
    // The local `develop` tracks `origin/develop`, so the base is read from what was last fetched.
    assert_eq!(behind["base"], FETCHED, "{behind}");
    assert_eq!(behind["mergeBase"], MERGE_BASE);
    assert_eq!(behind["tip"], TIP);
    assert_eq!(behind["level"], false);
    assert_eq!(
        behind["commits"],
        json!([{"hash": MOVED, "subject": "Lend books"}, {"hash": TIP, "subject": "Give books"}])
    );
}

#[test]
fn where_the_local_base_branch_tracks_no_remote_branch_the_base_is_read_from_it() {
    let yard = main_planned();
    let git = main_reading(&yard)
        .made(made(MERGE_BASE, "left", &[]))
        .made(made(OWN, "Shelve books", &["src/shelf.rs"]))
        .base("refs/heads/develop", MERGE_BASE)
        .logging(
            &format!("{MERGE_BASE}..refs/heads/develop"),
            &[made(TIP, "Lend books", &["src/lend.rs"])],
        );
    let read = read(&yard, &git, &yard.scratch);
    let behind = behind_in(&read);
    assert_eq!(behind["base"], "refs/heads/develop", "{behind}");
    assert_eq!(behind["tip"], TIP);
}

#[test]
fn an_assembly_whose_base_holds_no_commit_the_branch_lacks_reads_as_level_with_it() {
    let (yard, git) = main_moved(&[], |_| {});
    let read = read(&yard, &git, &yard.scratch);
    let behind = behind_in(&read);
    assert_eq!(behind["level"], true, "{behind}");
    assert_eq!(behind["tip"], MERGE_BASE);
    assert_eq!(
        (&behind["commits"], &behind["files"], &behind["nodes"]),
        (&json!([]), &json!([]), &json!([]))
    );
    assert_eq!(behind["touches"], false);
}

#[test]
fn a_read_gives_the_files_and_the_spec_nodes_the_move_touches() {
    let moved = [
        made(MOVED, "Keep the order", &[ADD_A_BOOK_PATH, "src/shelf.rs"]),
        made(
            TIP,
            "Absent books",
            &[&format!("spec/{ABSENT_FILE}"), "src/lend.rs"],
        ),
    ];
    let (yard, git) = main_moved(&moved, |tip| {
        tip.edit(
            "products/reading-list/shelf/add-a-book.yaml",
            "Books list in the order they were added.",
            "Books list in the order they were added, the oldest first.",
        );
        tip.edit(ABSENT_FILE, "changes nothing.", "changes nothing at all.");
    });
    let read = read(&yard, &git, &yard.scratch);
    let behind = behind_in(&read);
    // The branch changes `src/shelf.rs` too; a file under `spec/` counts by its nodes alone.
    let touches = |path: &str| &entry(behind, "files", ("path", path))["touches"];
    assert_eq!(touches("src/shelf.rs"), true, "{behind}");
    assert_eq!(touches("src/lend.rs"), false);
    assert_eq!(touches(ADD_A_BOOK_PATH), false);
    assert_eq!(behind["files"].as_array().unwrap().len(), 4, "{behind}");
    // The criterion lies beneath Add a book, which the answer names; the other beneath none.
    let in_order = entry(behind, "nodes", ("key", IN_ORDER));
    assert_eq!(
        (&in_order["kind"], &in_order["change"], &in_order["touches"]),
        (&json!("criterion"), &json!("changed"), &json!(true)),
        "{behind}"
    );
    let absent = entry(behind, "nodes", ("key", super::ABSENT));
    assert_eq!(absent["touches"], false, "{behind}");
    assert_eq!(behind["nodes"].as_array().unwrap().len(), 2, "{behind}");
    assert_eq!(behind["touches"], true);
}

#[test]
fn a_read_runs_no_git_fetch() {
    let moved = [made(TIP, "Lend books", &["src/lend.rs"])];
    let (yard, git) = main_moved(&moved, |_| {});
    let read = read(&yard, &git, &yard.scratch);
    assert_eq!(behind_in(&read)["tip"], TIP, "{read}");
    // The simulator answers no `git fetch`, and records each call it refuses.
    let refused =
        fs::read_to_string(yard.scratch.plant().join(UNSCRIPTED_FILE)).unwrap_or_default();
    let fetches: Vec<&str> = (refused.lines())
        .filter(|call| call.split(' ').any(|word| word == "fetch"))
        .collect();
    assert_eq!(fetches, Vec::<&str>::new());
}

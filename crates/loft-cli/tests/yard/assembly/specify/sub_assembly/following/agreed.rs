//! At Build between two tasks, the guards hold a rebase or a merge of the base whose move changes
//! what the intent or the approved spec diff agreed, through the Claude Yard hook, with git as the
//! simulator scripts it: it is denied before it runs, naming the nodes the move changes, until the
//! person answers a base-move question with a rebase, which holds the options of a move the branch
//! lacks. A move that changes no such node goes through whatever files it changes, and so does one
//! that brings a node in as the main's approved spec diff has it; while a sub-assembly of a main's
//! split has not passed its gate spec approved, a move of any node holds the main.

use software_plant::GitScenario;
use software_plant::git::Made;

use super::super::{ADD_A_BOOK_FILE, ADDED, at_once, main_planned};
use super::guards::{BASE, at_build, denial};
use super::touched::sorted;
use super::{
    ABSENT, ABSENT_PATH, MOVED, TIP, absent_changed, answered_with, asking, labels, made,
    main_reading, moved_base, moved_by, parts_dropped, says, touching,
};
use crate::common::Scratch;
use crate::common::served::served;
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;

/// A rebase and a merge that each bring the base, as last fetched, into the branch.
const BRINGING: [&str; 2] = ["git rebase origin/develop", "git merge origin/develop"];

/// The reason the hook denies each of [`BRINGING`] with in `yard`, where it denies it.
fn denials(yard: &Yard) -> Vec<Option<String>> {
    BRINGING.map(|command| denial(yard, command)).to_vec()
}

#[test]
fn at_build_a_move_that_changes_what_was_agreed_is_denied_naming_its_nodes_until_a_rebase_is_chosen()
 {
    let mut yard = at_build();
    yard.git = (touching(yard.git.clone(), false))
        .ancestry(BASE, TIP, true)
        .ancestry("develop", TIP, true);
    let _served = served(&yard);
    let before = snapshot(&yard.scratch.0);
    for reason in denials(&yard) {
        let reason = vec![reason.expect("denied")];
        let words = [
            "`follow-base-unasked`",
            "its move changes what the intent or the approved spec diff agreed",
            ABSENT,
            "base-move question",
        ];
        assert!(says(&reason, &words), "{reason:?}");
    }
    assert!(
        snapshot(&yard.scratch.0) == before,
        "a refusal changed a file"
    );
    let sent = yard.write("s1", &asking("move", "build", TIP).to_string(), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let options = [
        "Go on",
        "Rebase",
        "Rebase and go back to Specify",
        "Rebase and go back to Intent",
    ];
    assert_eq!(labels(&yard.read("s1", &[]), "move"), options);
    answered_with(&yard, "move", "Rebase");
    assert_eq!(denials(&yard), [None, None]);
}

#[test]
fn at_build_a_move_that_changes_no_agreed_node_goes_through_whatever_files_it_changes() {
    let mut yard = at_build();
    let files = ["src/shelf.rs", "src/lend.rs", "spec/loftspec.yaml"];
    yard.git = moved_by(yard.git.clone(), &files, |_| {}, false);
    let _served = served(&yard);
    assert_eq!(denials(&yard), [None, None]);
}

/// git as the main of `yard` sees it after a move of its base that changes Add a book's file and,
/// in a commit of its own, `src/lend.rs` and `files`, and leaves `spec/` at its tip as `tip`
/// leaves the Reading List.
fn main_moved(yard: &Yard, files: &[&str], tip: impl Fn(&Scratch)) -> GitScenario {
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    let mut lent = vec!["src/lend.rs"];
    lent.extend(files);
    let moved: [Made; 2] = [
        made(MOVED, "Shelve", &[&format!("spec/{ADD_A_BOOK_FILE}")]),
        made(TIP, "Lend", &lent),
    ];
    moved_base(main_reading(yard), &moved, (&based, &tipped))
}

#[test]
fn at_build_a_main_s_move_is_held_by_the_nodes_it_agreed_and_while_a_part_waits_by_any_node() {
    let mut yard = main_planned();
    yard.git = main_moved(&yard, &[], at_once);
    let _served = served(&yard);
    assert_eq!(denials(&yard), [None, None], "brought in as approved");
    // The criterion ABSENT, which neither the main's spec diff nor its answer names.
    yard.git = main_moved(&yard, &[ABSENT_PATH], absent_changed);
    for reason in denials(&yard) {
        let reason = vec![reason.expect("denied while a part waits")];
        assert!(
            says(&reason, &["`follow-base-unasked`", ABSENT]),
            "{reason:?}"
        );
    }
    parts_dropped(&yard);
    assert_eq!(denials(&yard), [None, None], "no part waits");
    yard.git = main_moved(&yard, &[], sorted);
    for reason in denials(&yard) {
        let reason = vec![reason.expect("denied for the approved spec diff's node")];
        assert!(
            says(&reason, &["`follow-base-unasked`", ADDED]),
            "{reason:?}"
        );
    }
}

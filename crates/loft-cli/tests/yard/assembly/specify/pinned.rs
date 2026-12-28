//! An approved spec diff pinned by its state root alone (the decision "An approved spec diff's
//! commit is found by its state root"), with git as the simulator scripts it: a read and the brief
//! at Build lead to the earliest commit of the branch, from its merge base with its base to its
//! head, whose `spec/` holds that state root, found again at each read; before `spec/` is committed
//! at that state, they say that no commit of the branch holds it, and give no other commit in its
//! place. After a rebase they lead to the rewritten commit, never to the one it replaced, and read
//! the same once git drops that one. A commit of `spec/` past Specify goes through where it holds
//! the pinned state root.

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::sub_assembly::{committing_spec, holding};
use super::{approve, assembly, moving, specified, specifying};
use crate::common::Scratch;
use crate::common::base::COMMIT;
use crate::common::served::{Served, log_of};
use crate::common::yard::claude::{PRODUCT, denied, hook, running};
use crate::common::yard::{Yard, document};
use crate::yard::assembly::STARTED;

/// The criterion Remove a book of the Reading List, which the spec diff changes.
const ABSENT: &str = "products/reading-list/shelf/remove-a-book.yaml";

/// The commit that committed `spec/` once the person approved the spec diff.
const COMMITTED: &str = "5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c";

/// A later commit of `spec/` whose `spec/` holds the approved state as well.
const LATER: &str = "5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d";

/// A commit whose `spec/` holds the approved state, which the branch does not hold.
const ELSEWHERE: &str = "e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5";

/// An Assembly in a tree that holds the Reading List, whose spec diff, changing a criterion where
/// `changes` says and else nothing, the person approved while `spec/` was not committed, its agent
/// at Build; git answers the merge base with `develop` as [`COMMIT`], which holds the Reading List,
/// and holds [`ELSEWHERE`], outside the branch, with `spec/` as approved.
fn approved(changes: bool) -> Yard {
    let mut yard = specifying(Yard::with_spec());
    if changes {
        yard.scratch
            .edit(ABSENT, "changes nothing.", "changes nothing at all.");
    }
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    let moved = yard.write("s1", &moving("specify", "build"), &[]);
    assert_eq!(moved["outcome"], "written", "{moved}");
    let git = (yard.git.clone().base("refs/heads/develop", COMMIT)).base("elsewhere", ELSEWHERE);
    yard.git = holding(git, ("elsewhere", &yard.scratch), 0x6000);
    yard
}

/// `yard`'s git, in which the branch holds `commits` since its merge base, each a commit of
/// `spec/` whose `spec/` holds the tree's as it now is.
fn committed(yard: &mut Yard, commits: &[&str]) {
    let mut git = committing_spec(yard.git.clone(), COMMIT, commits);
    for (number, commit) in commits.iter().enumerate() {
        let revision = format!("committed-{number}");
        git = holding(
            git.base(&revision, commit),
            (&revision, &yard.scratch),
            0x7000 + number * 0x100,
        );
    }
    yard.git = git;
}

/// The Assembly's brief, as session `s1`'s main agent asks for it.
fn brief(yard: &Yard) -> String {
    let output = yard.run(&["assembly", "brief", "--session", "s1"]);
    let briefed = document("assembly-brief", &output);
    briefed["text"].as_str().unwrap().to_owned()
}

#[test]
fn a_spec_diff_approved_before_spec_was_committed_leads_to_the_commit_that_then_committed_it() {
    let mut yard = approved(true);
    let before = assembly(&yard);
    let pin = &before["pins"][0];
    let diff = &before["specDiff"];
    assert_eq!(
        (&diff["pinned"], &diff["stateRoot"]),
        (&json!(true), &pin["stateRoot"])
    );
    // No commit of the branch holds the approved state yet, and none outside it is given.
    assert_eq!(
        (diff.get("commit"), &diff["committed"]),
        (None, &json!(false)),
        "{diff}"
    );
    assert_eq!(pin.get("commit"), None, "{pin}");
    // The commit of `spec/` made after the approval is found at the next read, with no new view,
    // approval or return.
    committed(&mut yard, &[COMMITTED, LATER]);
    let after = assembly(&yard);
    let diff = &after["specDiff"];
    assert_eq!(
        (&diff["commit"], diff.get("committed")),
        (&json!(COMMITTED), None),
        "{diff}"
    );
    assert_eq!(after["pins"][0]["commit"], COMMITTED);
    assert_ne!(
        diff["commit"], STARTED,
        "the commit checked out when the view was recorded"
    );
    assert_eq!(after["pins"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        (&after["station"], &after["returns"]),
        (&json!("build"), &json!([]))
    );
    assert_eq!(after["gates"][1], before["gates"][1]);
    // The page is given the same commit.
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let branch = yard.read("s1", &[])["branch"].as_str().unwrap().to_owned();
    let page = log_of(&yard, &served, &branch);
    assert_eq!(
        page["yardLog"]["assembly"]["specDiff"]["commit"], COMMITTED,
        "{page}"
    );
}

/// The commit of the base onto which the branch was rebased.
const ONTO: &str = "6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a6a";

/// The commit the rebase made of [`COMMITTED`], whose `spec/` holds the approved state as well.
const REWRITTEN: &str = "6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b";

/// `git` after a rebase of the branch onto [`ONTO`], which rewrote its commit of `spec/` as
/// [`REWRITTEN`], whose `spec/` holds `scratch`'s as it now is.
fn rebased(git: GitScenario, scratch: &Scratch) -> GitScenario {
    let git = committing_spec(git.base("refs/heads/develop", ONTO), ONTO, &[REWRITTEN]);
    holding(
        git.base("rewritten", REWRITTEN),
        ("rewritten", scratch),
        0x8000,
    )
}

#[test]
fn after_a_rebase_the_pin_leads_to_the_rewritten_commit_and_never_to_one_only_the_reflog_keeps() {
    let mut yard = approved(true);
    let unmade = yard.git.clone();
    committed(&mut yard, &[COMMITTED]);
    assert_eq!(assembly(&yard)["specDiff"]["commit"], COMMITTED);
    // git's reflog keeps COMMITTED, which the rebase replaced, and git still reads it.
    yard.git = rebased(yard.git.clone(), &yard.scratch);
    let read = assembly(&yard);
    assert_eq!(read["specDiff"]["commit"], REWRITTEN, "{read}");
    assert_eq!(read["pins"][0]["commit"], REWRITTEN);
    // Once git drops the commit the rebase replaced, the pinned spec diff reads the same.
    yard.git = rebased(unmade, &yard.scratch);
    let dropped = assembly(&yard);
    assert_eq!(
        (&dropped["specDiff"], &dropped["pins"]),
        (&read["specDiff"], &read["pins"])
    );
}

#[test]
fn a_pinned_spec_diff_that_changes_nothing_leads_to_the_merge_base_which_the_search_includes() {
    let mut yard = approved(false);
    assert_eq!(assembly(&yard)["specDiff"]["unchanged"], true);
    committed(&mut yard, &[LATER]);
    let read = assembly(&yard);
    assert_eq!(read["specDiff"]["commit"], COMMIT, "{read}");
    assert_eq!(read["pins"][0]["commit"], COMMIT);
}

#[test]
fn the_brief_at_build_names_the_pinned_state_root_and_the_commit_that_holds_it_or_that_none_does() {
    let mut yard = approved(true);
    let root = assembly(&yard)["specDiff"]["stateRoot"]
        .as_str()
        .unwrap()
        .to_owned();
    let unheld = format!(
        "Pinned when spec approved passed, at the state root `{root}`, which no commit of the \
         branch holds yet."
    );
    assert!(brief(&yard).contains(&unheld), "{}", brief(&yard));
    assert!(!brief(&yard).contains(ELSEWHERE));
    committed(&mut yard, &[COMMITTED]);
    let held = format!(
        "Pinned when spec approved passed, at the state root `{root}`, which the commit \
         `{COMMITTED}` of the branch holds."
    );
    assert!(brief(&yard).contains(&held), "{}", brief(&yard));
}

/// The reason the hook gives for denying session `s1`'s commit of `spec/`, with a page server
/// running; none where it lets the commit through.
fn commit_of_spec_denied(yard: &Yard) -> Option<String> {
    let _served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let document: Value = hook(yard, &running(yard, "git commit -m spec"), None);
    denied(&document).map(str::to_owned)
}

#[test]
fn a_commit_of_spec_at_build_goes_through_where_it_holds_the_pinned_state_root_and_else_is_denied()
{
    let mut yard = approved(true);
    // `spec/` is staged as the person approved it, through the shell.
    yard.git = yard.git.clone().with("M ", PRODUCT);
    assert_eq!(
        commit_of_spec_denied(&yard),
        None,
        "it holds the approved state"
    );
    yard.scratch.edit(
        ABSENT,
        "changes nothing at all.",
        "changes nothing at all, ever.",
    );
    let reason = commit_of_spec_denied(&yard).expect("a state other than the pinned one is denied");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
}

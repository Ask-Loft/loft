//! What a rebase holds back, through the commands: a rebase is a change of the merge base the
//! Assembly keeps, and what it brought is the commits between the two merge bases. Where they
//! change a spec node the Assembly's approved spec diff or its answer holds, no task is made
//! active and no block that serves a gate is sent until the person answers a base-move question
//! naming the new merge base or a later commit, each refusal naming the nodes and changing no
//! file; a node brought as the main's approved spec diff has it, as the commit the rebase rewrote
//! holds that spec diff, holds back nothing. A check whose last run came before the rebase reads as
//! not run since it.

use serde_json::{Value, json};
use software_plant::GitScenario;
use software_plant::git::Made;

use super::super::{ADD_A_BOOK_FILE, at_once, committing_spec, holding, main_planned};
use super::{
    ABSENT, ABSENT_PATH, FETCHED, MERGE_BASE, MOVED, TIP, absent_changed, answered_with, asking,
    at_qa, made, main_reading, refused, says, tracking,
};
use crate::common::Scratch;
use crate::common::yard::{Yard, block};
use crate::yard::assembly::checks::check;
use crate::yard::assembly::{CHECK, assembly, gated, planned, prove, work};

/// Keeps in the Assembly of `yard` its merge base with `origin/develop`, [`MERGE_BASE`], by a write
/// of a note to the stage `stage`, git answering as `tracking` leaves `yard`'s.
fn kept(yard: &mut Yard, stage: &str) {
    yard.git = tracking(yard.git.clone());
    let note = json!([{"id": "kept", "kind": "note", "stage": stage, "markdown": "Fetched."}]);
    let written = yard.write("s1", &note.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
}

/// `git`, in which the branch was rebased onto `onto`, the last of `brought`, the commits from
/// [`MERGE_BASE`] to it, so that its merge base with `origin/develop` is `onto`, with `spec/` at
/// [`MERGE_BASE`] the Reading List and at `onto` the Reading List as `tip` leaves it. The base and
/// the branch hold [`MOVED`] and [`TIP`], and [`MOVED`] comes before [`TIP`].
fn rebased(git: GitScenario, brought: &[Made], tip: impl Fn(&Scratch)) -> GitScenario {
    let onto = brought
        .last()
        .map_or(MERGE_BASE, |last| last.commit.as_str());
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    tip(&tipped);
    let git = git
        .with_config("remote.origin.url", "https://forge.example/shelf.git")
        .tracking("develop", "origin/develop")
        .base(FETCHED, onto)
        .logging(&format!("{onto}..{FETCHED}"), &[])
        .logging(&format!("{MERGE_BASE}..{onto}"), brought);
    let git = super::holding(
        git.base("merged-base", MERGE_BASE),
        ("merged-base", &based),
        0x3000,
    );
    let mut git = super::holding(git.base("onto", onto), ("onto", &tipped), 0x4000);
    for commit in [MOVED, TIP] {
        git = (git.ancestry(commit, FETCHED, true)).ancestry(commit, "HEAD", true);
    }
    (git.ancestry(onto, TIP, true)).ancestry(onto, MOVED, onto == MOVED)
}

/// The commit [`TIP`], which changes the criterion [`ABSENT`].
fn absent_brought() -> Vec<Made> {
    vec![made(TIP, "Absent books", &[ABSENT_PATH])]
}

/// The Assembly of `planned`, at Build, its merge base kept, after a rebase that brought
/// `brought`, leaving `spec/` as `tip` leaves the Reading List.
fn rebased_at_build(brought: &[Made], tip: impl Fn(&Scratch)) -> Yard {
    let mut yard = planned(Yard::with_spec());
    kept(&mut yard, "build");
    yard.git = rebased(yard.git.clone(), brought, tip);
    yard
}

/// The messages that refuse making the task `id` of `yard` active with `loft yard task`.
fn refused_activation(yard: &Yard, id: &str) -> Vec<String> {
    let args = ["task", id, "--state", "active", "--session", "s1"];
    refused(yard, ("task", &args), None)
}

/// Whether `loft yard task` makes the task `id` of `yard` active.
fn activates(yard: &Yard, id: &str) -> bool {
    yard.run(&["task", id, "--state", "active", "--session", "s1"])
        .status
        .success()
}

#[test]
fn a_rebase_that_changed_a_node_the_assembly_holds_to_holds_its_tasks_naming_the_node() {
    let yard = rebased_at_build(&absent_brought(), absent_changed);
    let messages = refused_activation(&yard, "work");
    assert!(
        says(&messages, &[ABSENT, "base-move question", TIP]),
        "{messages:?}"
    );
    let args = ["write", "--session", "s1"];
    let batch = json!([work("active")]).to_string();
    let messages = refused(&yard, ("write", &args), Some(&batch));
    assert!(says(&messages, &["`state`", ABSENT]), "{messages:?}");
}

#[test]
fn a_rebase_that_changed_a_node_the_assembly_holds_to_holds_a_block_that_serves_a_gate() {
    let mut yard = at_qa();
    kept(&mut yard, "qa");
    prove(&yard);
    yard.git = rebased(yard.git.clone(), &absent_brought(), absent_changed);
    // The check runs again after the rebase, so that only the rebase's change holds the request.
    check(&yard, CHECK, "0");
    let request = gated("ship-request", "ship", "ship-approved");
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&request));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(says(&messages, &["`gate`", ABSENT, TIP]), "{messages:?}");
}

#[test]
fn a_rebase_is_seen_as_a_change_of_the_merge_base_the_assembly_keeps() {
    let yard = rebased_at_build(&absent_brought(), absent_changed);
    // A note holds nothing back, and its write keeps the merge base the rebase left.
    let note = json!([{"id": "seen", "kind": "note", "stage": "build", "markdown": "Rebased."}]);
    let written = yard.write("s1", &note.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let kept: Vec<Value> = (assembly(&yard)["mergeBases"].as_array().unwrap().iter())
        .map(|kept| kept["commit"].clone())
        .collect();
    assert_eq!(kept, [json!(MERGE_BASE), json!(TIP)]);
    assert!(
        !activates(&yard, "work"),
        "the kept change still holds the task"
    );
}

#[test]
fn what_a_rebase_brought_is_the_commits_between_the_two_merge_bases() {
    // The rebase went onto MOVED; the change to the criterion came after it, with TIP.
    let mut yard = planned(Yard::with_spec());
    kept(&mut yard, "build");
    let brought = [made(MOVED, "Lend books", &["src/lend.rs"])];
    yard.git = rebased(yard.git.clone(), &brought, |_| {})
        .logging(&format!("{MOVED}..{FETCHED}"), &absent_brought());
    assert!(activates(&yard, "work"));
}

#[test]
fn a_rebase_that_brought_no_change_to_a_node_the_assembly_holds_to_holds_back_nothing() {
    let yard = rebased_at_build(&[made(TIP, "Lend books", &["src/lend.rs"])], |_| {});
    assert!(activates(&yard, "work"));
}

/// The commit a rebase of the main made of its commit of `spec/`, whose `spec/` holds the main's
/// approved state as well.
const REWRITTEN: &str = "6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b6b";

#[test]
fn a_node_a_rebase_brought_as_the_main_s_approved_spec_diff_has_it_holds_back_nothing() {
    let brought = [made(TIP, "Shelve", &[&format!("spec/{ADD_A_BOOK_FILE}")])];
    let sorted = |scratch: &Scratch| {
        scratch.edit(
            ADD_A_BOOK_FILE,
            "appears on the shelf.",
            "appears on the shelf, sorted.",
        );
    };
    for (tip, holds) in [(&at_once as &dyn Fn(&Scratch), false), (&sorted, true)] {
        let mut yard = main_planned();
        yard.git = main_reading(&yard);
        kept(&mut yard, "build");
        // The rebase rewrote the main's commit of `spec/` onto the tip, and git's reflog keeps the
        // one it replaced: the nodes are compared at the rewritten commit.
        let replayed = committing_spec(yard.git.clone(), TIP, &[REWRITTEN]);
        let replayed = holding(
            replayed.base("rewritten", REWRITTEN),
            ("rewritten", &yard.scratch),
            0x5000,
        );
        yard.git = rebased(replayed, &brought, tip);
        assert_eq!(activates(&yard, "launch"), !holds, "held: {holds}");
    }
}

#[test]
fn an_answer_naming_a_commit_at_or_after_the_new_merge_base_settles_the_rebase() {
    let yard = rebased_at_build(&absent_brought(), absent_changed);
    // MOVED comes before the new merge base, TIP, and settles nothing.
    for (id, commit, settles) in [("earlier", MOVED, false), ("moved", TIP, true)] {
        let asked = yard.write("s1", &asking(id, "build", commit).to_string(), &["--send"]);
        assert_eq!(asked["outcome"], "written", "{asked}");
        answered_with(&yard, id, "Go on");
        assert_eq!(activates(&yard, "work"), settles, "{commit}");
    }
    // The question on the move the branch holds keeps what the rebase brought of it.
    let read = yard.read("s1", &[]);
    let moved = &block(&read, "moved")["version"]["body"]["baseMove"];
    assert_eq!(moved["held"], true, "{moved}");
    assert_eq!(moved["nodes"][0]["key"], ABSENT, "{moved}");
}

#[test]
fn a_check_whose_last_run_came_before_a_rebase_reads_as_not_run_and_one_run_after_counts() {
    let mut yard = at_qa();
    kept(&mut yard, "qa");
    prove(&yard);
    yard.git = rebased(
        yard.git.clone(),
        &[made(TIP, "Lend books", &["src/lend.rs"])],
        |_| {},
    );
    let request = gated("ship-request", "ship", "ship-approved");
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&request));
    assert!(says(&messages, &[CHECK]), "{messages:?}");
    // Once a write keeps the new merge base, a read gives the check as not run since.
    let note = json!([{"id": "seen", "kind": "note", "stage": "qa", "markdown": "Rebased."}]);
    assert_eq!(
        yard.write("s1", &note.to_string(), &[])["outcome"],
        "written"
    );
    let unrun = json!([{"check": CHECK, "passed": false}]);
    assert_eq!(assembly(&yard)["qa"]["checks"], unrun);
    let again = check(&yard, CHECK, "0");
    let passing = json!([{"check": CHECK, "run": again, "passed": true}]);
    assert_eq!(assembly(&yard)["qa"]["checks"], passing);
    let sent = yard.write("s1", &request, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
}

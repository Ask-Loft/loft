//! What a move of the base that touches an Assembly at Specify, QA or Ship holds back while it
//! waits on the person: no block that serves a gate is sent, the person's approval passes no gate,
//! nor does a withdrawal of what waited after it, a sub-assembly's `spec-change` view passes none,
//! saying so, and no pull request is recorded as open, each refusal naming the move and changing
//! no file. A move that touches nothing holds back nothing, and neither does one the person
//! answered, whatever they chose.

use serde_json::{Value, json};

use super::super::{at_once, main_planned, read, sub_started, viewed, write_in};
use super::{
    ABSENT_PATH, FETCHED, TIP, absent_changed, answered_with, asking, at_qa, made, moved_base,
    moved_by, refused, says, touching,
};
use crate::common::Scratch;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::endings::approved_to_ship;
use crate::yard::assembly::{answering, approve, assembly, gated, prove, specified, specifying};

/// The ship request's batch.
fn ship_request() -> String {
    gated("ship-request", "ship", "ship-approved")
}

/// The messages that refuse sending the ship request of `yard`, changing no file.
fn refused_ship(yard: &Yard) -> Vec<String> {
    let args = ["write", "--session", "s1", "--send"];
    refused(yard, ("write", &args), Some(&ship_request()))
}

/// The Assembly of [`at_qa`], ready to ship, after its base moved as `moved` makes git say.
fn ready_to_ship(
    moved: impl FnOnce(software_plant::GitScenario) -> software_plant::GitScenario,
) -> Yard {
    let mut yard = at_qa();
    prove(&yard);
    yard.git = moved(yard.git.clone());
    yard
}

/// Whether `written`, the document of a write, is written.
fn is_written(written: &Value) -> bool {
    written["outcome"] == "written"
}

#[test]
fn a_move_that_touches_an_assembly_at_qa_holds_its_ship_request_naming_the_move() {
    let yard = ready_to_ship(|git| touching(git, false));
    let messages = refused_ship(&yard);
    assert!(
        says(
            &messages,
            &["`gate`", TIP, "base-move question", "`src/shelf.rs`"]
        ),
        "{messages:?}"
    );
}

#[test]
fn a_move_that_touches_nothing_of_the_assembly_holds_back_nothing() {
    let yard = ready_to_ship(|git| moved_by(git, &["src/lend.rs"], |_| {}, false));
    let sent = yard.write("s1", &ship_request(), &["--send"]);
    assert!(is_written(&sent), "{sent}");
}

#[test]
fn a_move_the_person_answered_holds_back_nothing_whatever_they_chose() {
    for label in ["Go on", "Rebase"] {
        let yard = ready_to_ship(|git| touching(git, false));
        let asked = yard.write("s1", &asking("moved", "qa", TIP).to_string(), &["--send"]);
        assert!(is_written(&asked), "{asked}");
        answered_with(&yard, "moved", label);
        let sent = yard.write("s1", &ship_request(), &["--send"]);
        assert!(is_written(&sent), "{label}: {sent}");
    }
}

/// The base as an agent names it by its branch, as git last fetched it.
const BASE_BY_NAME: &str = "origin/develop";
/// The base's tip once it moved on past [`TIP`], changing `src/shelf.rs` again.
const LATER: &str = "b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3b3";

#[test]
fn an_answer_to_a_question_naming_the_base_by_its_branch_settles_no_later_move() {
    let mut yard = at_qa();
    prove(&yard);
    let before = yard.git.clone();
    // The base moved to TIP; the agent names the move by the base's branch, which git resolves to
    // TIP now, and a name git resolves to no commit is refused, changing no file.
    yard.git = touching(before.clone(), false)
        .naming(BASE_BY_NAME, TIP)
        .ancestry(BASE_BY_NAME, FETCHED, true)
        .ancestry(BASE_BY_NAME, "HEAD", false);
    let nowhere = asking("nowhere", "qa", "origin/nowhere").to_string();
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&nowhere));
    assert!(
        says(&messages, &["`baseMove`", "`origin/nowhere`"]),
        "{messages:?}"
    );
    let asked = yard.write(
        "s1",
        &asking("moved", "qa", BASE_BY_NAME).to_string(),
        &["--send"],
    );
    assert!(is_written(&asked), "{asked}");
    let read = yard.read("s1", &[]);
    let kept = &block(&read, "moved")["version"]["body"]["baseMove"]["commit"];
    assert_eq!(kept, TIP, "the question keeps the commit its name named");
    answered_with(&yard, "moved", "Go on");
    // The base moves on to LATER, which touches the Assembly too; the base's branch now names
    // LATER.
    let (based, tipped) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    absent_changed(&tipped);
    let moves = [
        made(TIP, "Lend books", &["src/shelf.rs", ABSENT_PATH]),
        made(LATER, "Lend more books", &["src/shelf.rs"]),
    ];
    yard.git = moved_base(before, &moves, (&based, &tipped))
        .naming(BASE_BY_NAME, LATER)
        .ancestry(LATER, FETCHED, true)
        .ancestry(LATER, "HEAD", false)
        .ancestry(LATER, LATER, true)
        .ancestry(LATER, TIP, false)
        .ancestry(LATER, BASE_BY_NAME, true);
    let messages = refused_ship(&yard);
    assert!(
        says(&messages, &["`gate`", LATER, "base-move question"]),
        "{messages:?}"
    );
}

#[test]
fn a_block_that_serves_a_gate_is_not_sent_at_specify_while_a_touching_move_waits() {
    let mut yard = specifying(Yard::with_spec());
    yard.git = touching(yard.git.clone(), false);
    let args = ["write", "--session", "s1", "--send"];
    let messages = refused(&yard, ("write", &args), Some(&specified("view", "spec")));
    assert!(
        says(&messages, &[TIP, "base-move question"]),
        "{messages:?}"
    );
}

#[test]
fn the_person_s_approval_passes_no_gate_while_a_touching_move_waits_and_does_once_they_answer() {
    let mut yard = specifying(Yard::with_spec());
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert!(is_written(&sent), "{sent}");
    // The base moves once the spec diff is sent, and the person approves it after.
    yard.git = touching(yard.git.clone(), false);
    approve(&yard, "spec");
    assert_eq!(assembly(&yard)["station"], "specify");
    let asked = yard.write(
        "s1",
        &asking("moved", "specify", TIP).to_string(),
        &["--send"],
    );
    assert!(is_written(&asked), "{asked}");
    answered_with(&yard, "moved", "Go on");
    assert_eq!(assembly(&yard)["station"], "build");
}

#[test]
fn a_withdrawal_after_the_person_s_approval_passes_no_gate_while_a_touching_move_waits() {
    let mut yard = specifying(Yard::with_spec());
    let question = json!({"id": "shelf", "kind": "question", "stage": "specify",
                          "prompt": "Which shelf?", "header": "Shelf",
                          "options": [{"label": "Top"}, {"label": "Bottom"}]});
    let view = json!({"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"});
    let batch = json!([view, answering("spec"), question]).to_string();
    let sent = yard.write("s1", &batch, &["--send"]);
    assert!(is_written(&sent), "{sent}");
    // The base moves once the spec diff is sent; the person approves it, and the question that
    // still waited is withdrawn.
    yard.git = touching(yard.git.clone(), false);
    approve(&yard, "spec");
    let submission = sent["submission"].as_str().unwrap();
    let output = yard.run(&["withdraw", "--session", "s1", "--submission", submission]);
    assert_eq!(document("withdraw", &output)["outcome"], "withdrawn");
    assert_eq!(assembly(&yard)["station"], "specify");
    let asked = yard.write(
        "s1",
        &asking("moved", "specify", TIP).to_string(),
        &["--send"],
    );
    assert!(is_written(&asked), "{asked}");
    answered_with(&yard, "moved", "Go on");
    assert_eq!(assembly(&yard)["station"], "build");
}

#[test]
fn a_pull_request_is_not_recorded_as_open_while_a_touching_move_waits() {
    let mut yard = approved_to_ship();
    yard.git = touching(yard.git.clone(), false);
    let args = [
        "assembly",
        "pr",
        "--session",
        "s1",
        "--number",
        "7",
        "--state",
        "open",
        "--url",
        "https://forge.example/shelf/pull/7",
        "--commit",
        "c7c7c7c",
    ];
    let messages = refused(&yard, ("assembly-pr", &args), None);
    assert!(
        says(&messages, &["open", TIP, "base-move question"]),
        "{messages:?}"
    );
    let asked = yard.write("s1", &asking("moved", "ship", TIP).to_string(), &["--send"]);
    assert!(is_written(&asked), "{asked}");
    answered_with(&yard, "moved", "Go on");
    let output = yard.run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn a_sub_assembly_s_spec_change_view_passes_no_gate_while_a_touching_move_waits() {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    at_once(&sub);
    let moved = touching(git.clone(), false);
    let view = json!([{"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"}]);
    let (code, written) = write_in(&yard, &moved, &sub, &view, &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"]["holds"], true, "{written}");
    // The write says the gate stays unpassed, and names the move.
    let note = written["part"]["held"].as_str().unwrap_or_default();
    assert!(
        note.contains(TIP) && note.contains("base-move question"),
        "{written}"
    );
    let held = read(&yard, &moved, &sub);
    assert_eq!(held["yardLog"]["assembly"]["station"], "specify", "{held}");
    // Level with its base, the same view passes the gate.
    let (code, written) = write_in(&yard, &git, &sub, &viewed("again"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"].get("held"), None, "{written}");
    let level = read(&yard, &git, &sub);
    assert_eq!(level["yardLog"]["assembly"]["station"], "build", "{level}");
}

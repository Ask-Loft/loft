//! What a started sub-assembly is refused through the commands, changing no file: an intent of its
//! own, since its main's is its own, and a return to Intent, since its intent and its spec diff
//! change in its main.

use std::fs;

use serde_json::json;
use software_plant::GitScenario;

use super::{SUB, main_planned, path, run, seen_from, start};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// A main at Build with its plan approved, and its sub-assembly Keep a shelf started beside it,
/// with git as the sub-assembly's worktree sees it.
fn started() -> (Yard, Scratch, GitScenario) {
    let yard = main_planned();
    let sub = Scratch::empty();
    let git = seen_from(&yard, (&sub, SUB), true, &[]);
    let (code, started) = start(&yard, &git, (&sub, "shelf"), &[]);
    assert_eq!(code, Some(0), "{started}");
    (yard, sub, git)
}

#[test]
fn an_intent_approval_sent_for_a_sub_assembly_is_refused_saying_the_main_s_intent_is_its_own() {
    let (yard, sub, git) = started();
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let batch = json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "Mine",
                        "markdown": "My own.", "gate": "intent-agreed"}]);
    let tree = path(&sub);
    let input = yard.scratch.home().join("batch.json");
    fs::write(&input, batch.to_string()).unwrap();
    let input = input.display().to_string();
    let args = [
        "write",
        "--session",
        "s1",
        "--send",
        "--tree",
        &tree,
        "--input",
        &input,
    ];
    let output = run(&yard, &git, &args);
    let refused = document("write", &output);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(
        message.contains("the main Assembly's intent is the sub-assembly's"),
        "{message}"
    );
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed");
}

#[test]
fn a_sub_assembly_sent_back_to_order_is_refused_saying_to_send_the_main_back_instead() {
    let (yard, sub, git) = started();
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let tree = path(&sub);
    let args = [
        "assembly",
        "back",
        "--session",
        "s1",
        "--to",
        "order",
        "--reason",
        "Rethink it.",
        "--tree",
        &tree,
    ];
    let output = run(&yard, &git, &args);
    let refused = document("assembly-back", &output);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    let error = &refused["errors"][0];
    assert_eq!(error["kind"], "station");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("its intent and its spec diff change in its main Assembly"),
        "{message}"
    );
    assert!(
        message.contains("send the main Assembly back instead"),
        "{message}"
    );
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed");
}

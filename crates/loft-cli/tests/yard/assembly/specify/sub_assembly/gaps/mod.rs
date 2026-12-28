//! A spec gap a sub-assembly's Build finds, raised by its agent in its main's Yard Log (the Feature
//! "Raise a spec gap in the main"): a `question` of the main's Build with a `gap` that names the
//! sub-assembly and the nodes of its part the gap stands on, which `loft` completes with the
//! sub-assembly's name and branch and each node's kind and name, and gives the options to send the
//! main back to Specify and to set the gap aside. A gap the split, the sub-assembly's station or
//! its part does not hold is refused, as is one with options of its own, and no file changes.

mod answered;

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::main_returns::{SHARE, SHARER, Worktree, split, started};
use super::shipping::{AGENT, in_tree, main_git};
use super::{ADDED, SUB, main_planned};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, block};
use crate::yard::assembly::SERVED;

/// What the agent of Keep a shelf found that its part does not say.
const PROMPT: &str = "No criterion says in what order the shelf lists its books.";

/// The name of [`ADDED`] as the main's approved spec diff has it.
const ADDED_NAME: &str = "A book added with a title and an author appears on the shelf at once.";

/// The options `loft` gives a gap.
const SEND_BACK: &str = "Send back to Specify";
const SET_ASIDE: &str = "Set aside";

/// The question `id` of the main's Build that raises a gap of the sub-assembly `number` standing
/// on `nodes`, with `prompt`.
fn gap(id: &str, number: u32, nodes: &[&str], prompt: &str) -> Value {
    json!({"id": id, "kind": "question", "stage": "build", "header": "Spec gap",
           "prompt": prompt, "gap": {"subAssembly": number, "nodes": nodes}})
}

/// `batch` sent by the agent of `session` to the main's Yard Log, in the main's worktree, with git
/// answering from `git`: its exit status and document.
fn raised_by(yard: &Yard, git: &GitScenario, session: &str, batch: &Value) -> (Option<i32>, Value) {
    let input = yard.scratch.home().join("gap.json");
    fs::write(&input, batch.to_string()).unwrap();
    let input = input.display().to_string();
    let args = ["write", "--input", &input, "--send"];
    in_tree(yard, git, (&yard.scratch, session), ("write", &args))
}

/// The gap `batch` raised in the main by the agent of Keep a shelf: written.
fn raised(yard: &Yard, git: &GitScenario, batch: &Value) {
    let (code, written) = raised_by(yard, git, AGENT, batch);
    assert_eq!(code, Some(0), "{written}");
}

/// The block `id` of the main's Yard Log, as its agent reads it.
fn main_block(yard: &Yard, id: &str) -> Value {
    block(&yard.read("s1", &[]), id).clone()
}

/// The messages that refuse `batch` sent by the agent of `session` to the main's Yard Log, no file
/// of which changes in any of `trees`.
fn refused(
    yard: &Yard,
    git: &GitScenario,
    (session, batch): (&str, &Value),
    trees: &[&Scratch],
) -> Vec<String> {
    let before: Vec<_> = trees.iter().map(|tree| snapshot(&tree.0)).collect();
    let (code, refused) = raised_by(yard, git, session, batch);
    assert_eq!(code, Some(1), "{refused}");
    let after: Vec<_> = trees.iter().map(|tree| snapshot(&tree.0)).collect();
    assert!(after == before, "a file changed");
    (refused["errors"].as_array().unwrap().iter())
        .map(|error| error["message"].as_str().unwrap().to_owned())
        .collect()
}

/// Asserts that one of `messages` holds each of `words`.
fn names(messages: &[String], words: &[&str]) {
    assert!(
        messages
            .iter()
            .any(|message| words.iter().all(|words| message.contains(words))),
        "{words:?}: {messages:?}"
    );
}

#[test]
fn a_gap_raised_in_the_main_reads_with_its_sub_assembly_and_each_node_it_stands_on() {
    let (yard, _shelf, _share, git) = split();
    raised(&yard, &git, &json!([gap("gap", 1, &[ADDED], PROMPT)]));
    let raised = main_block(&yard, "gap");
    let body = &raised["version"]["body"];
    let named = json!({
        "subAssembly": {"number": 1, "name": "Keep a shelf", "branch": SUB},
        "nodes": [{"key": ADDED, "kind": "criterion", "name": ADDED_NAME}],
    });
    assert_eq!(body["gap"], named, "{raised}");
    let labels: Vec<&Value> = (body["options"].as_array().unwrap().iter())
        .map(|option| &option["label"])
        .collect();
    assert_eq!(labels, [SEND_BACK, SET_ASIDE], "{raised}");
    assert_eq!(body["multiple"], false);
    // It reads as open until the person answers it.
    assert_eq!(raised.get("closure"), None, "{raised}");
}

#[test]
fn a_gap_that_names_no_node_is_written_all_the_same() {
    let (yard, _shelf, _share, git) = split();
    let unnamed = "Nothing says how a shelf is backed up.";
    raised(&yard, &git, &json!([gap("gap", 1, &[], unnamed)]));
    let body = &main_block(&yard, "gap")["version"]["body"];
    assert_eq!(body["gap"]["nodes"], json!([]), "{body}");
    assert_eq!(body["gap"]["subAssembly"]["number"], 1);
}

#[test]
fn a_gap_that_names_no_sub_assembly_of_the_split_is_refused_naming_the_number() {
    let (yard, shelf, share, git) = split();
    let batch = json!([gap("gap", 7, &[], PROMPT)]);
    let trees = [&yard.scratch, &shelf.0, &share.0];
    let messages = refused(&yard, &git, (AGENT, &batch), &trees);
    names(&messages, &["sub-assembly 7", "split"]);
}

#[test]
fn a_gap_whose_sub_assembly_is_not_at_build_is_refused_naming_its_station() {
    let yard = main_planned();
    // Share it has started, and stands at Specify until its part is written onto its tree.
    let (share, share_git): Worktree = started(&yard, (SHARE, "share", SHARER));
    let git = main_git(&yard, &[(&share, SHARE)]);
    let batch = json!([gap("gap", 2, &[SERVED], PROMPT)]);
    let trees = [&yard.scratch, &share];
    let messages = refused(&yard, &git, (SHARER, &batch), &trees);
    names(&messages, &["sub-assembly 2", "Specify"]);
    // Keep a shelf has not started at all.
    let batch = json!([gap("gap", 1, &[ADDED], PROMPT)]);
    let messages = refused(&yard, &share_git, (SHARER, &batch), &trees);
    names(&messages, &["sub-assembly 1", "not started"]);
}

#[test]
fn a_gap_that_names_a_node_outside_its_sub_assembly_s_part_is_refused_naming_the_node() {
    let (yard, shelf, share, git) = split();
    // SERVED is a criterion of Share it's part, not of Keep a shelf's.
    let batch = json!([gap("gap", 1, &[ADDED, SERVED], PROMPT)]);
    let trees = [&yard.scratch, &shelf.0, &share.0];
    let messages = refused(&yard, &git, (AGENT, &batch), &trees);
    names(&messages, &[SERVED, "sub-assembly 1"]);
    assert!(
        !messages.iter().any(|message| message.contains(ADDED)),
        "{messages:?}"
    );
}

#[test]
fn a_gap_written_to_an_assembly_with_no_split_is_refused() {
    let (yard, (shelf, shelf_git), _share, _git) = split();
    // The sub-assembly's own Yard Log holds no split.
    let input = yard.scratch.home().join("gap.json");
    fs::write(&input, json!([gap("gap", 1, &[], PROMPT)]).to_string()).unwrap();
    let input = input.display().to_string();
    let before = snapshot(&shelf.0);
    let args = ["write", "--input", &input, "--send"];
    let (code, refused) = in_tree(&yard, &shelf_git, (&shelf, AGENT), ("write", &args));
    assert_eq!(code, Some(1), "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("no split"), "{message}");
    assert!(snapshot(&shelf.0) == before, "a file changed");
}

#[test]
fn options_written_for_a_gap_are_refused() {
    let (yard, shelf, share, git) = split();
    let mut asked = gap("gap", 1, &[ADDED], PROMPT);
    asked["options"] = json!([{"label": "Keep it"}, {"label": "Change it"}]);
    let trees = [&yard.scratch, &shelf.0, &share.0];
    let messages = refused(&yard, &git, (AGENT, &json!([asked])), &trees);
    names(&messages, &["options", "write none"]);
}

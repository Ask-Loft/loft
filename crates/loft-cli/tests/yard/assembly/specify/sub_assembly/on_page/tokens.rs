//! A main Assembly's tokens as the page server gives them to the page: the total of its whole
//! intent, its own sums and each started sub-assembly's apart, read from the sub-assembly's own
//! Yard Log in the worktree on its branch, else from the record the Yard home keeps of a shipped
//! one, else named as left out; and the main's own sums by task leave out its task for a
//! sub-assembly, whose tokens are the sub-assembly's.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::following::main_reading;
use super::super::shipping::{self, AGENT, merged_in, sub_at_ship};
use super::super::{MAIN, SUB, main_planned, path, sub_started};
use super::serving;
use crate::common::Scratch;
use crate::common::served::log_of;
use crate::common::yard::{Yard, block};

/// The four counts `[input, cacheRead, cacheWrite, output]` as the page server gives them.
fn counts([input, read, write, output]: [u64; 4]) -> Value {
    json!({ "input": input, "cacheRead": read, "cacheWrite": write, "output": output })
}

/// Writes into the Yard Log of `branch` in the worktree `tree` the totals file of session
/// `session`, whose main agent's requests on `opus` count `four`, with `more` lines of YAML.
fn counted(tree: &Path, branch: &str, session: &str, four: [u64; 4], more: &str) {
    let [input, read, write, output] = four;
    let fields =
        format!("input: {input}\n  cacheRead: {read}\n  cacheWrite: {write}\n  output: {output}");
    let text = format!(
        "format: yardtokens/3\nsession: {session}\nhost: claude-code\ntokens:\n  {fields}\n\
         agents:\n  - agent: main\n    model: opus\n    {}\n{more}",
        fields.replace("\n  ", "\n    ")
    );
    let folder = tree.join(".yard").join(branch).join("tokens");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(format!("{session}.yaml")), text).unwrap();
}

/// The key of the main's block `id`.
fn key_of(yard: &Yard, id: &str) -> Value {
    block(&yard.read("s1", &[]), id)["key"].clone()
}

/// The main's token sums as the page reads them, its tree served beside the worktrees git lists.
fn sums_of(yard: &Yard) -> Value {
    let served = serving(yard);
    log_of(yard, &served, MAIN)["tokenSums"].clone()
}

#[test]
fn a_main_s_whole_intent_is_its_own_total_and_the_total_of_each_sub_assembly_that_started() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    counted(&yard.scratch.0, MAIN, "s1", [10, 0, 0, 0], "");
    counted(&sub.0, SUB, AGENT, [5, 4, 3, 2], "");
    yard.git = shipping::main_git(&yard, &[(&sub, SUB)]);
    let sums = sums_of(&yard);
    assert_eq!(sums["all"], counts([10, 0, 0, 0]), "the main's own: {sums}");
    let intent = &sums["intent"];
    assert_eq!(intent["tokens"], counts([15, 4, 3, 2]), "{intent}");
    assert_eq!(intent.get("partial"), None, "{intent}");
    let started = intent["subAssemblies"].as_array().unwrap();
    assert_eq!(
        started.len(),
        1,
        "the second, not yet started, adds nothing: {intent}"
    );
    assert_eq!(started[0]["number"], 1);
    assert_eq!(started[0]["name"], "Keep a shelf");
    assert_eq!(started[0]["tokens"], counts([5, 4, 3, 2]));
    assert_eq!(started[0]["from"], "tree");
}

#[test]
fn a_sub_assembly_s_sums_are_its_own_yard_log_s_by_its_stages_its_sessions_and_its_agents() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    let staged = "noStage:\n  input: 0\nstages:\n  - stage: one\n    input: 5\n    cacheRead: 4\n    \
                  cacheWrite: 3\n    output: 2\n";
    counted(&sub.0, SUB, AGENT, [5, 4, 3, 2], staged);
    counted(&sub.0, SUB, "s3", [1, 0, 0, 0], "");
    yard.git = shipping::main_git(&yard, &[(&sub, SUB)]);
    let sums = sums_of(&yard);
    let first = &sums["intent"]["subAssemblies"][0];
    assert_eq!(first["tokens"], counts([6, 4, 3, 2]), "{first}");
    assert_eq!(
        first["stages"],
        json!([{"stage": "one", "tokens": counts([5, 4, 3, 2])}]),
        "{first}"
    );
    let sessions: Vec<&Value> = (first["sessions"].as_array().unwrap().iter())
        .map(|session| &session["session"])
        .collect();
    assert_eq!(sessions, [AGENT, "s3"], "{first}");
    assert_eq!(first["sessions"][0]["host"], "claude-code");
    assert_eq!(first["sessions"][0]["tokens"], counts([5, 4, 3, 2]));
    assert_eq!(
        first["agents"],
        json!([{"host": "claude-code", "agent": "main", "model": "opus", "provider": "unknown",
                "tokens": counts([6, 4, 3, 2])}]),
        "{first}"
    );
}

#[test]
fn a_sub_assembly_s_requests_count_once_in_its_own_sums_and_never_in_the_main_s() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    counted(&yard.scratch.0, MAIN, "s1", [10, 0, 0, 0], "");
    counted(&sub.0, SUB, AGENT, [5, 0, 0, 0], "");
    yard.git = shipping::main_git(&yard, &[(&sub, SUB)]);
    let sums = sums_of(&yard);
    let own: Vec<&Value> = (sums["sessions"].as_array().unwrap().iter())
        .map(|session| &session["session"])
        .collect();
    assert_eq!(own, ["s1"], "the main's own sessions: {sums}");
    assert_eq!(sums["all"]["input"], 10);
    assert_eq!(sums["intent"]["tokens"]["input"], 15, "{sums}");
}

#[test]
fn a_read_of_the_main_gives_its_task_for_a_sub_assembly_the_sub_assembly_s_total_and_sessions() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    counted(&sub.0, SUB, AGENT, [5, 4, 3, 2], "");
    yard.git = shipping::main_git(&yard, &[(&sub, SUB)]);
    let sums = sums_of(&yard);
    let first = &sums["intent"]["subAssemblies"][0];
    assert_eq!(first["task"], key_of(&yard, "shelf"), "{first}");
    assert_eq!(first["tokens"], counts([5, 4, 3, 2]));
    let sessions = first["sessions"].as_array().unwrap();
    assert!(
        sessions.iter().all(|session| session["session"] != "s1"),
        "the main agent's session is none of the task's: {first}"
    );
    assert_eq!(sessions[0]["session"], AGENT);
}

#[test]
fn the_main_s_own_sums_by_task_leave_out_its_task_for_a_sub_assembly() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    let (shelf, launch) = (key_of(&yard, "shelf"), key_of(&yard, "launch"));
    let tasks = format!(
        "tasks:\n  - task: {}\n    input: 7\n  - task: {}\n    input: 3\nnoTask:\n  input: 1\n",
        shelf.as_str().unwrap(),
        launch.as_str().unwrap()
    );
    counted(&yard.scratch.0, MAIN, "s1", [11, 0, 0, 0], &tasks);
    counted(&sub.0, SUB, AGENT, [5, 0, 0, 0], "");
    yard.git = shipping::main_git(&yard, &[(&sub, SUB)]);
    let sums = sums_of(&yard);
    assert_eq!(
        sums["tasks"],
        json!([{"task": launch, "tokens": {"input": 3}}]),
        "{sums}"
    );
    assert_eq!(
        sums["noTask"],
        json!({"input": 8}),
        "the main's own requests toward it count under no task"
    );
    let nodes: Vec<&Value> = (sums["nodes"].as_array().unwrap().iter())
        .map(|node| &node["node"])
        .collect();
    assert_eq!(nodes.len(), 1, "only the nodes the launch serves: {sums}");
    assert_eq!(sums["intent"]["tokens"]["input"], 16, "{sums}");
}

#[test]
fn a_started_sub_assembly_whose_counts_cannot_be_read_is_named_and_marks_the_whole_partial() {
    let mut yard = main_planned();
    let (sub, _) = sub_started(&yard, |_| {});
    counted(&yard.scratch.0, MAIN, "s1", [10, 0, 0, 0], "");
    counted(&sub.0, SUB, AGENT, [5, 0, 0, 0], "");
    yard.git = main_reading(&yard);
    let sums = sums_of(&yard);
    let intent = &sums["intent"];
    assert_eq!(intent["partial"], true, "{intent}");
    assert_eq!(
        intent["unread"],
        json!([{"number": 1, "name": "Keep a shelf"}])
    );
    assert_eq!(
        intent["tokens"],
        counts([10, 0, 0, 0]),
        "the main's own alone"
    );
    assert_eq!(intent["subAssemblies"], json!([]), "{intent}");
}

#[test]
fn a_shipped_sub_assembly_no_worktree_holds_is_summed_from_the_record_the_yard_home_keeps() {
    let mut yard = main_planned();
    let (sub, git) = sub_at_ship(&yard);
    counted(&sub.0, SUB, AGENT, [5, 4, 3, 2], "");
    // A linked worktree's, whose repository is the main's.
    let git_dir = |tree: &Scratch| format!("{}/.git", path(tree));
    let linked = git.common_dir(&git_dir(&yard.scratch), &git_dir(&sub));
    let (code, merged) = merged_in(&yard, &linked, (&sub, AGENT), &[]);
    assert_eq!(code, Some(0), "{merged}");
    counted(&yard.scratch.0, MAIN, "s1", [10, 0, 0, 0], "");
    yard.git = main_reading(&yard);
    let sums = sums_of(&yard);
    let intent = &sums["intent"];
    assert_eq!(intent.get("partial"), None, "{intent}");
    assert_eq!(intent["tokens"], counts([15, 4, 3, 2]), "{intent}");
    let first = &intent["subAssemblies"][0];
    assert_eq!(first["from"], "shipped", "{first}");
    assert_eq!(first["tokens"], counts([5, 4, 3, 2]));
    assert_eq!(first["task"], key_of(&yard, "shelf"), "the task's tokens");
}

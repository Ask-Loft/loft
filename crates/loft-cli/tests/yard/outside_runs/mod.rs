//! `loft yard usage`: the tokens of a run no Loft hook saw, recorded by the task assigned to its
//! session and counted toward that task's stage, through the page server that runs or, with none
//! running, as it would count them; and the run as one turn of its session's main agent.

mod counting;
mod listener;
mod recording;
mod refusals;
mod turns;

use std::fs;
use std::process::Output;

use serde_json::{Value, json};

use crate::common::stderr;
use crate::common::yard::events::{log, session_file};
use crate::common::yard::{Yard, document};

/// A review stage of session `s1`'s main agent, with `r1` assigned to the Codex session `t1`,
/// `r2` to another session and `r3` to none.
const REVIEW: &str = r#"[
  {"id": "review", "kind": "stage", "title": "Review", "status": "active"},
  {"id": "r1", "kind": "task", "stage": "review", "title": "Codex review", "state": "active",
   "assignee": {"host": "codex", "session": "t1"}},
  {"id": "r2", "kind": "task", "stage": "review", "title": "Another review", "state": "active",
   "assignee": {"host": "codex", "session": "t2"}},
  {"id": "r3", "kind": "task", "stage": "review", "title": "Unassigned", "state": "open"}
]"#;

/// The key under which session `t1` of Codex keeps its files.
const T1: &str = "codex~t1";

/// The time each request of [`request`] names.
const AT: &str = "2026-01-01T10:00:05Z";

fn reviewing() -> Yard {
    let yard = Yard::new();
    let written = yard.write("s1", REVIEW, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// A request of model `model` with event id `id` and the counts `tokens`, at [`AT`].
fn request(id: &str, model: &str, tokens: &Value) -> Value {
    json!({ "eventId": id, "model": model, "at": AT, "tokens": tokens })
}

fn counts(input: u64, read: u64, write: u64, output: u64) -> Value {
    json!({ "input": input, "cacheRead": read, "cacheWrite": write, "output": output })
}

/// The run `t1` of Codex, recorded by `task`, with `requests`.
fn run_of(task: &str, requests: &[Value]) -> Value {
    json!({ "host": "codex", "session": "t1", "task": task, "requests": requests })
}

/// Writes `run` into a file of the scratch home and gives its path.
fn input(yard: &Yard, run: &Value) -> String {
    let path = yard.scratch.home().join("usage.json");
    fs::write(&path, run.to_string()).unwrap();
    path.display().to_string()
}

fn usage(yard: &Yard, run: &Value) -> (Output, Value) {
    usage_under(yard, run, &[])
}

/// [`usage`], with `variables` set in the command's environment.
fn usage_under(yard: &Yard, run: &Value, variables: &[(&str, &str)]) -> (Output, Value) {
    let path = input(yard, run);
    let output = yard.run_under(&["usage", "--input", &path], variables);
    let result = document("usage", &output);
    (output, result)
}

fn stage_key(yard: &Yard) -> String {
    let read = yard.read("s1", &[]);
    read["stages"][0]["key"].as_str().unwrap().to_owned()
}

fn totals(yard: &Yard) -> String {
    session_file(yard, "tokens", T1).expect("the run's totals file")
}

/// Asserts that `run` is refused with an error of `kind` that says `words`, and that nothing of
/// the run's session was written.
fn refused(yard: &Yard, run: &Value, kind: &str, words: &str) {
    let path = input(yard, run);
    let output = yard.run(&["usage", "--input", &path]);
    assert_refusal(yard, &output, kind, words);
}

fn assert_refusal(yard: &Yard, output: &Output, kind: &str, words: &str) {
    let result = document("usage", output);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    assert_eq!(result["outcome"], "refused");
    assert_eq!(result["errors"][0]["kind"], kind, "{result}");
    assert!(result["errors"].to_string().contains(words), "{result}");
    assert_eq!(session_file(yard, "tokens", T1), None);
    assert_eq!(log(yard, T1), Vec::<Value>::new());
}

//! The mod's events as a test posts them to a page server, and the event logs and session files
//! they leave.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::{ASK, BRANCH, Yard};

/// Yard Log with its stage active for session `s1`'s main agent and `q1` sent, and a page server.
pub fn open() -> (Yard, Served) {
    let yard = Yard::new();
    yard.write("s1", ASK, &["--send"]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// The directory of `yard`'s tree, as an event names it.
pub fn dir(yard: &Yard) -> String {
    yard.scratch.0.canonicalize().unwrap().display().to_string()
}

/// `object` with each field of `more`.
pub fn merged(mut object: Value, more: &Value) -> Value {
    for (name, value) in more.as_object().unwrap() {
        object[name] = value.clone();
    }
    object
}

/// The rule and the response of each breach among `events`.
pub fn breaches(events: &[Value]) -> Vec<(String, String)> {
    let breaches = events.iter().filter(|event| event["kind"] == "guard");
    let text = |event: &Value, field: &str| event[field].as_str().unwrap().to_owned();
    breaches
        .map(|event| (text(event, "rule"), text(event, "response")))
        .collect()
}

/// An event of `kind` of session `s1`'s main agent in `yard`'s tree at second `second` of
/// 10:00, with `more` fields.
pub fn event(yard: &Yard, kind: &str, second: u32, more: &Value) -> Value {
    let event = json!({
        "session": "s1",
        "dir": dir(yard),
        "at": format!("2026-01-01T10:00:{second:02}.250Z"),
        "kind": kind,
    });
    merged(event, more)
}

pub fn tokens(input: u64, read: u64, write: u64, output: u64) -> Value {
    json!({ "input": input, "cacheRead": read, "cacheWrite": write, "output": output })
}

pub fn post(served: &Served, events: &[Value]) -> Value {
    let reply = served.post_as_mod("/api/events", &json!(events));
    assert_eq!(reply.status, 200);
    reply.json()
}

/// A session's file of `yard`'s Yard Log, as text: its live copy in the worktree's git directory
/// where there is one, as Yard Log's readers take it, else the copy in Yard Log's folder.
pub fn session_file(yard: &Yard, folder: &str, session: &str) -> Option<String> {
    session_file_on(yard, BRANCH, folder, session)
}

/// [`session_file`] of the Yard Log of `branch`.
pub fn session_file_on(yard: &Yard, branch: &str, folder: &str, session: &str) -> Option<String> {
    let name = format!("{folder}/{session}.yaml");
    fs::read_to_string(yard.live(branch).join(&name))
        .or_else(|_| fs::read_to_string(yard.folder(branch).join(&name)))
        .ok()
}

/// Session `session`'s event log, a line to an event.
pub fn log(yard: &Yard, session: &str) -> Vec<Value> {
    let path: PathBuf = yard
        .scratch
        .home()
        .join(".yard/events")
        .join(format!("{session}.jsonl"));
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The events of session `session`'s event log that its agents posted, leaving out those a
/// write of Yard Log made, such as a stage made active.
pub fn posted_log(yard: &Yard, session: &str) -> Vec<Value> {
    log(yard, session)
        .into_iter()
        .filter(|event| event["via"] != "write")
        .collect()
}

/// The key of the stage `shape` and of the one submission.
pub fn keys(yard: &Yard) -> (String, String) {
    let read = yard.read("s1", &[]);
    let stage = read["stages"][0]["key"].as_str().unwrap().to_owned();
    let submission = read["submissions"][0]["open"][0]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    (stage, submission)
}

/// The turn's start that carries the session's descriptor.
pub fn described(yard: &Yard, consults: bool) -> Value {
    event(
        yard,
        "turn.start",
        0,
        &json!({ "adapter": consulting_descriptor(consults) }),
    )
}

/// A tool call's start at `second`, with `more` fields.
pub fn started(yard: &Yard, call: &str, second: u32, more: &Value) -> Value {
    let fields = merged(json!({ "call": call, "tool": "Read" }), more);
    event(yard, "tool.start", second, &fields)
}

pub fn descriptor(usage: &[&str]) -> Value {
    json!({"format":"yard-adapter/1", "version":"1.0.0", "capabilities": {
        "events":["turn.start", "turn.end", "request"], "usage":usage,
        "nativeQuestions":false, "nativePlans":false, "taskMirroring":true
    }})
}

/// A Codex request as the adapter posts it: `write` in its tokens where it is measured, and
/// `source` as its `usageSource`.
pub fn request(yard: &Yard, second: u32, source: Option<Value>, write: Option<u64>) -> Value {
    let mut tokens = json!({"input":70,"cacheRead":30,"output":5});
    if let Some(write) = write {
        tokens["cacheWrite"] = json!(write);
    }
    let mut row = event(
        yard,
        "request",
        second,
        &json!({"host":"codex","model":"fixture","tokens":tokens}),
    );
    if let Some(source) = source {
        row["usageSource"] = source;
    }
    row
}

/// A descriptor that declares `consults`, or one that does not.
pub fn consulting_descriptor(consults: bool) -> Value {
    let mut adapter = descriptor(&["input", "cacheRead", "output"]);
    if consults {
        adapter["capabilities"]["consults"] = json!(true);
    }
    adapter
}

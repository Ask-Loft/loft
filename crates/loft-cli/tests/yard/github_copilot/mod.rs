//! `loft yard hook --provider github-copilot` through the shipped binary, on the native hook objects
//! the Copilot runtime sends for a hook registered by its `PascalCase` name: a session's start and end,
//! the person's prompt, a turn's end and a tool call. The Copilot CLI and the Copilot target of a local
//! VS Code workspace run that one runtime, and each sent the objects of `captured.json`, whose ids,
//! paths and words are made up.

mod activity;
mod answers;
mod context;
mod delegates;
mod guards;
mod identity;
pub mod native;
// The skill's commands and the contracts run in a Unix shell.
#[cfg(unix)]
mod plugin;
mod request;
mod shell;
mod tools;
mod wire;
mod workspace;

use std::collections::BTreeMap;
use std::process::{Child, Output};
use std::time::Duration;

use serde_json::{Value, json};

use crate::common::yard::events::{dir as root, posted_log};
use crate::common::yard::{Yard, document};
use crate::common::{stderr, within};
use crate::yard::grok_build::{assert_refused, kept, open, stopped, untouched_until, with};

/// The arguments that run the hook.
pub const HOOK: [&str; 3] = ["hook", "--provider", "github-copilot"];

/// The Yard host of both clients.
pub const HOST: &str = "github-copilot";

/// The variables the runtime sets: one for its hooks, and one for the agent's shell.
const PROJECT_DIR: &str = "COPILOT_PROJECT_DIR";
const SHELL_SESSION: &str = "COPILOT_AGENT_SESSION_ID";

/// A new session's start in the scratch tree, opened with a prompt.
fn start(yard: &Yard, session: &str) -> Value {
    json!({
        "hook_event_name": "SessionStart",
        "session_id": session,
        "timestamp": "2026-01-01T00:00:00.000Z",
        "cwd": root(yard),
        "source": "new",
        "initial_prompt": "SECRET prompt",
    })
}

/// The prompt `words` the person submits in `session`, in the scratch tree.
fn prompt(yard: &Yard, session: &str, words: &str) -> Value {
    json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": session,
        "timestamp": "2026-01-01T00:00:01.000Z",
        "cwd": root(yard),
        "prompt": words,
    })
}

/// `hook` with the field `name` holding `value`.
fn but(hook: &Value, name: &str, value: impl Into<Value>) -> Value {
    with(hook.clone(), &[(name, Some(value.into()))])
}

/// Runs `hook` with `variables` set.
fn run_under(yard: &Yard, hook: &Value, variables: &[(&str, &str)]) -> Output {
    yard.run_with_under(&HOOK, &hook.to_string(), variables)
}

/// The native reply of a run of the hook that succeeded, from its document, held to its schema.
fn answered(output: &Output) -> Value {
    assert!(output.status.success(), "{}", stderr(output));
    document("hook", output)["hookOutput"].clone()
}

/// The native reply to `hook`.
pub fn reply(yard: &Yard, hook: &Value) -> Value {
    answered(&run_under(yard, hook, &[]))
}

/// The native reply to `hook`, which has to come within `time`.
pub fn reply_within(yard: &Yard, hook: &Value, time: Duration) -> Value {
    let path = yard.scratch.home().join("hook.json");
    std::fs::write(&path, hook.to_string()).unwrap();
    let running = yard.spawn(&[&HOOK[..], &["--input", path.to_str().unwrap()]].concat());
    answered_within(running, time)
}

/// The native reply of the hook that is `running`, which has to come within `time`.
pub fn answered_within(mut running: Child, time: Duration) -> Value {
    if !within(time, || running.try_wait().unwrap().is_some()) {
        running.kill().unwrap();
        panic!("the hook still waits after {time:?}");
    }
    answered(&running.wait_with_output().unwrap())
}

/// The events of `session` that the page server took.
fn log(yard: &Yard, session: &str) -> Vec<Value> {
    posted_log(yard, &format!("{HOST}~{session}"))
}

/// Everything Yard keeps but the activity of session `s2`, which a served prompt adds to.
fn kept_beside_activity(yard: &Yard) -> [BTreeMap<String, Vec<u8>>; 2] {
    let own = format!("{HOST}/s2/");
    let mut kept = kept(yard);
    kept[0].retain(|path, _| !path.starts_with(&own));
    kept
}

/// The context `reply` holds, which holds nothing else.
fn context_of(reply: &Value) -> String {
    let names: Vec<&String> = reply.as_object().unwrap().keys().collect();
    assert_eq!(names, ["additionalContext"], "{reply}");
    reply["additionalContext"].as_str().unwrap().to_owned()
}

/// The context `hook` gives its agent.
fn context(yard: &Yard, hook: &Value) -> String {
    context_of(&reply(yard, hook))
}

/// The context `hook` gives its agent where a page server it starts takes `port`.
fn context_at(yard: &Yard, hook: &Value, port: u16) -> String {
    let port = port.to_string();
    let args = [&HOOK[..], &["--port", &port]].concat();
    context_of(&answered(&yard.run_with(&args, &hook.to_string())))
}

/// Asserts that `hook` is refused with an error document and nothing of what it held.
fn refused(yard: &Yard, hook: &Value) {
    assert_refused(&run_under(yard, hook, &[]), &hook.to_string());
}

/// Runs `check` on a repository with Yard Log open and a page server named, and asserts that no file
/// of Yard's changed, as a start that is served then changes some.
fn untouched(check: impl FnOnce(&Yard)) {
    untouched_until(check, |yard| {
        context(yard, &start(yard, "control"));
        HOST
    });
}

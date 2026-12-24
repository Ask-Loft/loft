//! Driving the Claude Code hook in a test: its input, its run and what it answers, the guards it
//! applies, and the events it records.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::path::Path;

use serde_json::{Value, json};

use crate::common::served::Served;
#[cfg(unix)]
use crate::common::snapshot::copy_tree;
use crate::common::stderr;
#[cfg(unix)]
use crate::common::workspace;
use crate::common::yard::events::{breaches, log};
use crate::common::yard::{BRANCH, Yard, document};

/// Gives `home` the Claude Code plugin, installed and turned on as Claude Code keeps it.
#[cfg(unix)]
pub fn claude_plugin(home: &Path) {
    let claude = home.join(".claude/plugins/cache/ask-loft/loft/1");
    copy_tree(&workspace().join("plugins/claude/loft"), &claude);
    let installed = json!({"version": 2, "plugins": {"loft@ask-loft": [
        {"scope": "user", "installPath": claude, "version": "1"}
    ]}});
    let enabled = json!({"enabledPlugins": {"loft@ask-loft": true}});
    for (file, text) in [
        ("plugins/installed_plugins.json", installed),
        ("settings.json", enabled),
    ] {
        fs::write(home.join(".claude").join(file), text.to_string()).unwrap();
    }
}

/// A hook object of Claude Code's for `event`, in the scratch tree, for `session`.
pub fn input(yard: &Yard, event: &str, session: &str) -> Value {
    json!({
        "session_id": session,
        "transcript_path": "/tmp/transcript.jsonl",
        "cwd": yard.scratch.0.canonicalize().unwrap(),
        "hook_event_name": event,
        "permission_mode": "default",
    })
}

/// Runs the hook on `input`, handed the Claude Code process `pid` where one is given, and gives
/// its document, held to its schema.
pub fn hook(yard: &Yard, input: &Value, pid: Option<&str>) -> Value {
    let mut args = vec!["claude", "hook"];
    if let Some(pid) = pid {
        args.extend(["--host-pid", pid]);
    }
    let output = yard.run_with(&args, &input.to_string());
    assert!(output.status.success(), "{}", stderr(&output));
    document("claude-hook", &output)
}

/// The context a hook's document gives, where it gives one.
pub fn context(document: &Value) -> Option<&str> {
    document["hookOutput"]["hookSpecificOutput"]["additionalContext"].as_str()
}

/// The Reading List's product file, under `spec/`.
pub const PRODUCT: &str = "spec/products/reading-list/product.yaml";

/// A repository holding the Reading List's `spec/`, with Yard Log open on an active stage and
/// its page server serving it.
pub fn served() -> (Yard, Served) {
    let yard = Yard::with_spec();
    let stage = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;
    yard.write("s1", stage, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// A `PreToolUse` of session `s1`'s main agent that runs `command`.
pub fn running(yard: &Yard, command: &str) -> Value {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Bash");
    start["tool_input"] = json!({"command": command});
    start
}

/// The reason a hook's document denies its tool call with, where it denies it.
pub fn denied(document: &Value) -> Option<&str> {
    let output = &document["hookOutput"]["hookSpecificOutput"];
    (output["permissionDecision"] == "deny").then(|| output["permissionDecisionReason"].as_str())?
}

/// The `guard` events of session `s1`'s event log: each one's rule and response.
pub fn guards(yard: &Yard) -> Vec<(String, String)> {
    breaches(&log(yard, "s1"))
}

/// Sends approval `id` in stage `stage`, which the person approves.
pub fn approved(yard: &Yard, stage: &str, id: &str) {
    let approval = json!([{"id": id, "kind": "approval", "stage": stage, "title": "Spec",
        "markdown": id}]);
    yard.write("s1", &approval.to_string(), &["--send"]);
    yard.answer(
        "s1",
        &json!([{"block": id, "verdict": "approved"}]).to_string(),
    );
}

/// Records the `spec-change` view `id` in stage `stage`.
pub fn viewed(yard: &Yard, stage: &str, id: &str) {
    let view = json!([{"id": id, "kind": "loft", "stage": stage, "view": "spec-change"}]);
    yard.write("s1", &view.to_string(), &[]);
}

/// A hook of `event` of session `s1`'s main agent naming the permission mode `mode`.
pub fn moded(yard: &Yard, event: &str, mode: &str) -> Value {
    let mut moded = input(yard, event, "s1");
    moded["permission_mode"] = json!(mode);
    moded
}

/// The kinds of the events session `s1`'s event log holds, in order.
pub fn kinds(yard: &Yard) -> Vec<String> {
    log(yard, "s1")
        .iter()
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect()
}

/// Decides `p1` on the page.
pub fn decide(yard: &Yard, served: &Served, outcome: &Value) {
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let sent = json!({"tree": tree, "branch": BRANCH, "answers": [outcome]});
    let reply = served.post_as_page("/api/answer", &sent);
    assert_eq!(reply.status, 200, "{}", reply.json());
}

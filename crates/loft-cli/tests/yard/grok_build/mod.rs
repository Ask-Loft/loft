//! `loft yard hook --provider grok-build` through the shipped binary, on the native hook objects
//! of Grok Build's two local clients: `sessionStart` as the Agents Window sends it, and
//! `session_start` as the Terminal UI does, its aliases included.

#[cfg(target_os = "macos")]
mod contract;
#[cfg(unix)]
mod guide;
mod identity;
mod privacy;
mod startup;
mod wire;
mod workspace;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::process::{Output, Stdio};

use loft_ports::lock;
use serde_json::{Value, json};

use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, Yard, document, name_server};
use crate::common::{stderr, stdout};

/// The arguments that run the hook.
const HOOK: [&str; 3] = ["hook", "--provider", "grok-build"];

/// The Yard hosts of the Agents Window and of the Terminal UI.
const WINDOW: &str = "grok-build";
const TERMINAL: &str = "grok-build-tui";

/// What no reply, diagnostic or record may hold.
const SECRET: &str = "SECRET";

/// The scratch tree by its real path, as a client names it.
fn root(yard: &Yard) -> String {
    let root = yard.scratch.0.canonicalize().unwrap();
    root.display().to_string()
}

/// The Agents Window's object for a new conversation in the scratch tree.
fn window(yard: &Yard, session: &str) -> Value {
    json!({
        "hook_event_name": "sessionStart",
        "conversation_id": session,
        "session_id": session,
        "workspace_roots": [root(yard)],
        "is_background_agent": false,
    })
}

/// The Terminal UI's object for a new session in the scratch tree, with both aliases it sends, as
/// the contract with the real client finds it.
fn terminal(yard: &Yard, session: &str) -> Value {
    json!({
        "hookEventName": "session_start",
        "sessionId": session,
        "cwd": root(yard),
        "workspaceRoot": root(yard),
        "timestamp": "2026-01-01T00:00:00.000000+00:00",
        "permissionMode": "default",
        "source": "new",
        "hook_event_name": "SessionStart",
        "session_id": session,
        "permission_mode": "default",
    })
}

/// `hook` with each of `fields` set, or removed where it is given none.
fn with(mut hook: Value, fields: &[(&str, Option<Value>)]) -> Value {
    let object = hook.as_object_mut().unwrap();
    for (name, value) in fields {
        match value {
            Some(value) => drop(object.insert((*name).to_owned(), value.clone())),
            None => drop(object.remove(*name)),
        }
    }
    hook
}

fn run(yard: &Yard, hook: &Value) -> Output {
    yard.run_with(&HOOK, &hook.to_string())
}

/// Runs the hook on `input`, given on standard input, with `extra` arguments.
fn piped(yard: &Yard, input: &[u8], extra: &[&str]) -> Output {
    let mut child = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .arg("yard")
        .args(HOOK)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

/// The native reply to `hook`, from its document, held to its schema.
fn reply(yard: &Yard, hook: &Value) -> Value {
    let output = run(yard, hook);
    assert!(output.status.success(), "{hook}: {}", stderr(&output));
    document("hook", &output)["hookOutput"].clone()
}

/// The context the Agents Window's `hook` gives its agent.
fn context(yard: &Yard, hook: &Value) -> String {
    let reply = reply(yard, hook);
    let context = reply["additional_context"].as_str();
    context.unwrap_or_else(|| panic!("{reply}")).to_owned()
}

/// Everything Yard keeps: the machine's files and the tree.
fn kept(yard: &Yard) -> [BTreeMap<String, Vec<u8>>; 2] {
    let machine = yard.scratch.home().join(".yard");
    let machine = if machine.exists() {
        snapshot(&machine)
    } else {
        BTreeMap::new()
    };
    [machine, snapshot(&yard.scratch.0)]
}

/// Runs `check` on a repository with Yard Log open and a page server named, where a read of Yard
/// Log would add the tree to those served and a marked one would record its revision, and
/// asserts that it did neither, nor anything else.
fn untouched(check: impl FnOnce(&Yard)) {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    name_server(&yard, 7500);
    let server = yard.scratch.home().join(".yard/server.lock");
    let held = lock::lock(&server).unwrap();
    let before = kept(&yard);
    check(&yard);
    assert_eq!(kept(&yard), before, "Yard's state changed");
    // The same repository does show a read.
    reply(&yard, &window(&yard, "control"));
    assert!(
        yard.home_file("last-read.json")
            .to_string()
            .contains("control")
    );
    assert!(
        yard.home_file("trees.json")
            .to_string()
            .contains(&root(&yard))
    );
    drop(held);
}

/// Asserts that `hook` is refused with an error document and nothing of what it held.
fn refused(yard: &Yard, hook: &Value) {
    let output = run(yard, hook);
    assert_eq!(output.status.code(), Some(1), "{hook}: {}", stdout(&output));
    let document = document("hook", &output);
    assert_eq!(document["outcome"], "error", "{hook}");
    assert!(document.get("hookOutput").is_none(), "{hook}");
    assert_eq!(document["errors"].as_array().unwrap().len(), 1, "{hook}");
    for said in [stdout(&output), stderr(&output)] {
        assert!(!said.contains(SECRET), "{hook}: {said}");
    }
}

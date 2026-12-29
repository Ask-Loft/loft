//! What the Yard home keeps of a session's sight of the Loft mod's Yard tools: the mod's record
//! that it registered them in the session, which `loft yard claude hook --registered` writes once
//! a session, and the session's first call of one of them, which the command hook hears. Both lie
//! in the session's file under `~/.yard/claude/activity/`, and nothing under the working tree.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::common::stderr;
use crate::common::yard::claude::{hook, input};
use crate::common::yard::{EPOCH_TEXT, Yard, document};

/// Yard's tools as the mod registers them in a session.
const TOOLS: [&str; 3] = [
    "mcp__loft__yard_read",
    "mcp__loft__yard_write",
    "mcp__loft__yard_wait",
];

/// Yard Log open on an active stage by session `s1`.
fn open() -> Yard {
    let yard = Yard::new();
    let stage = r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#;
    yard.write("s1", stage, &[]);
    yard
}

/// Records, as the mod does, that it registered `tools` in `session`, and gives the command's
/// document, held to its schema.
pub fn registered(yard: &Yard, session: &str, tools: &[&str]) -> Value {
    let given = json!({ "session": session, "tools": tools });
    let output = yard.run_with(&["claude", "hook", "--registered"], &given.to_string());
    assert!(output.status.success(), "{}", stderr(&output));
    document("claude-hook", &output)
}

/// The call of `tool` by `session`'s main agent as it starts.
pub fn called(yard: &Yard, session: &str, tool: &str) -> Value {
    let mut started = input(yard, "PreToolUse", session);
    started["tool_name"] = json!(tool);
    started["tool_input"] = json!({});
    started["tool_use_id"] = json!(format!("toolu-{tool}"));
    hook(yard, &started, None)
}

/// What the Yard home keeps of `session` between the command hooks.
fn kept(yard: &Yard, session: &str) -> Value {
    let path = (yard.scratch.home())
        .join(".yard/claude/activity")
        .join(format!("{session}.json"));
    fs::read_to_string(path).map_or(json!({}), |text| serde_json::from_str(&text).unwrap())
}

/// Every file under `dir` but git's own, by its path within it.
fn files(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|name| name == ".git") {
            continue;
        }
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.push(path.display().to_string());
        }
    }
    found.sort();
    found
}

#[test]
fn the_mod_s_registration_of_yard_s_tools_is_recorded_with_the_session_the_host_the_tools_and_the_time()
 {
    let yard = open();
    let done = registered(&yard, "s1", &TOOLS);
    assert_eq!(done["outcome"], "recorded", "{done}");
    assert_eq!(
        kept(&yard, "s1")["registered"],
        json!({"host": "claude-code", "session": "s1", "tools": TOOLS, "at": EPOCH_TEXT})
    );
}

#[test]
fn the_registration_is_recorded_once_a_session_and_never_in_the_working_tree() {
    let yard = open();
    let before = files(&yard.scratch.0);
    registered(&yard, "s1", &TOOLS);
    registered(&yard, "s1", &TOOLS[..1]);
    assert_eq!(kept(&yard, "s1")["registered"]["tools"], json!(TOOLS));
    assert_eq!(files(&yard.scratch.0), before);
}

#[test]
fn a_session_s_first_call_of_one_of_yard_s_tools_is_kept_and_a_call_of_another_tool_is_not() {
    let yard = open();
    called(&yard, "s1", "Read");
    assert_eq!(kept(&yard, "s1").get("called"), None);
    called(&yard, "s1", "mcp__loft__yard_write");
    called(&yard, "s1", "mcp__loft__yard_read");
    assert_eq!(
        kept(&yard, "s1")["called"],
        json!({"tool": "mcp__loft__yard_write", "at": EPOCH_TEXT})
    );
}

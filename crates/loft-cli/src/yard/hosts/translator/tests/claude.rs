//! Claude Code in the conformance scenarios: what happens comes through both of its paths, the
//! command hook the plugin runs and the observations the Loft mod sends, through their
//! production code. Claude Code runs a tool call's `PreToolUse` within the call the mod
//! observes, a prompt's `UserPromptSubmit` before the turn the mod sees start and a turn's
//! `Stop` before the mod sees it end, and goes on with a turn a `Stop` keeps going, naming that
//! in `stop_hook_active` at the next. The events of both paths reach the session's event log as
//! the page server records a post of them, so that the guards hear them as they would.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::hosts::{At, Happens};
use crate::yard::hosts::claude;

/// The time every observation was made at, 2026-01-01T00:00:00Z.
const OBSERVED_AT: &str = "2026-01-01T00:00:00Z";

/// The model each request and subagent runs on.
const MODEL: &str = "a-model";

/// What the harness keeps of a session: the events both paths posted, whether the last `Stop`
/// kept the turn going, and how many observations it made.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    events: Vec<Value>,
    held_open: bool,
    observed: u64,
}

/// The file the harness keeps `session` in, under the machine's `~/.yard/`.
pub fn state(machine: &Path, session: &str) -> PathBuf {
    machine
        .join("claude-conformance")
        .join(format!("{session}.json"))
}

/// What the mod observes of `kind` of the agent `at` names, with `more`.
fn observed(at: At, kind: &str, more: Value) -> Value {
    let mut observation = json!({"kind": kind, "session": at.session, "dir": at.dir,
        "at": OBSERVED_AT});
    if let Some((id, kind)) = at.subagent {
        observation["agent"] = json!({"id": id, "type": kind.unwrap_or("subagent")});
    }
    merged(observation, more)
}

/// Claude Code's own words for what `happens`: the command hook it runs, where it runs one, and
/// what the mod observes of it, within the hook's call and after it.
pub fn hook(at: At, happens: Happens) -> Value {
    let turn = || json!({"turn": at.turn});
    let (event, more, after): (Option<&str>, Value, Vec<Value>) = match happens {
        Happens::SessionStarts => (Some("SessionStart"), json!({"source": "startup"}), vec![]),
        Happens::SessionEnds => (Some("SessionEnd"), json!({"reason": "other"}), vec![]),
        Happens::Prompt(words) => (
            Some("UserPromptSubmit"),
            json!({ "prompt": words }),
            vec![observed(at, "turn.start", turn())],
        ),
        Happens::TurnEnds => (
            Some("Stop"),
            json!({}),
            vec![observed(at, "turn.end", turn())],
        ),
        Happens::Interrupted => (None, json!({}), vec![observed(at, "turn.end", turn())]),
        Happens::SubagentStarts => (
            Some("SubagentStart"),
            json!({}),
            vec![observed(at, "subagent.start", json!({ "model": MODEL }))],
        ),
        Happens::SubagentEnds => (
            None,
            json!({}),
            vec![
                observed(at, "turn.end", turn()),
                observed(at, "subagent.end", json!({})),
            ],
        ),
        Happens::Requested(_, input, output) => {
            let tokens = json!({"input": input, "cacheRead": 0, "cacheWrite": 0, "output": output});
            let request = json!({"turn": at.turn, "model": MODEL, "tools": [], "tokens": tokens});
            (None, json!({}), vec![observed(at, "request", request)])
        }
        tool => return tool_hook(at, tool),
    };
    composite(at, event.map(|event| (event, more)), &[], &after)
}

/// Claude Code's own words for a tool call's start or end.
fn tool_hook(at: At, happens: Happens) -> Value {
    let called = |tool: &str, call: &str, input: &Value| json!({"tool_name": tool, "tool_use_id": call, "tool_input": input});
    let started = |tool: &str, call: &str, input: Value| {
        let start = observed(
            at,
            "tool.start",
            json!({"tool": tool, "call": call, "input": input}),
        );
        composite(
            at,
            Some(("PreToolUse", called(tool, call, &input))),
            &[start],
            &[],
        )
    };
    match happens {
        Happens::Runs(call, line) => started("Bash", call, json!({ "command": line })),
        Happens::Edits(call, paths) => {
            let [path] = paths else {
                panic!("Claude Code's edit names one file: {paths:?}");
            };
            started("Write", call, json!({ "file_path": path }))
        }
        Happens::Ends(call, failed, gave) => {
            let name = if failed == Some(true) {
                "PostToolUseFailure"
            } else {
                "PostToolUse"
            };
            let mut hook = called("Bash", call, &json!({"command": "?"}));
            hook["tool_response"] = json!({ "stdout": gave });
            let mut end = json!({"tool": "Bash", "call": call});
            if let Some(failed) = failed {
                end["failed"] = json!(failed);
            }
            let ended = observed(at, "tool.end", end);
            composite(at, Some((name, hook)), &[], &[ended])
        }
        Happens::Edited(call) => {
            let hook = called("Write", call, &json!({}));
            let end = json!({"tool": "Write", "call": call, "failed": false});
            let ended = observed(at, "tool.end", end);
            composite(at, Some(("PostToolUse", hook)), &[], &[ended])
        }
        _ => unreachable!("not a tool call's start or end"),
    }
}

/// The hook of `event` with `more`, the observations made `within` it and `after` it.
fn composite(at: At, event: Option<(&str, Value)>, within: &[Value], after: &[Value]) -> Value {
    let command = event.map(|(name, more)| {
        let mut hook = json!({
            "hook_event_name": name,
            "session_id": at.session,
            "cwd": at.dir,
            "transcript_path": "/tmp/transcript.jsonl",
            "permission_mode": if at.planning { "plan" } else { "default" },
        });
        if let Some((id, kind)) = at.subagent {
            hook["agent_id"] = json!(id);
            if let Some(kind) = kind {
                hook["agent_type"] = json!(kind);
            }
        }
        merged(hook, more)
    });
    json!({"session": at.session, "within": within, "command": command, "after": after})
}

fn merged(mut value: Value, more: Value) -> Value {
    if let (Some(fields), Value::Object(more)) = (value.as_object_mut(), more) {
        fields.extend(more);
    }
    value
}

/// Claude Code's answer to what `composite` tells, through both of its paths.
pub fn answered(composite: &Value) -> Result<Value, String> {
    let session = composite["session"].as_str().unwrap_or_default();
    let home = Home::from_env().unwrap();
    let path = state(home.dir(), session);
    let mut kept: Kept = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut events = Vec::new();
    let mut reply = json!({});
    if let Some(command) = composite["command"].as_object() {
        let mut command = Value::Object(command.clone());
        match command["hook_event_name"].as_str() {
            Some("Stop") => command["stop_hook_active"] = json!(kept.held_open),
            Some("UserPromptSubmit") => kept.held_open = false,
            _ => {}
        }
        let (answer, posted) = claude::answered(command, 7411)?;
        reply = answer;
        events.extend(posted);
    }
    events.extend(observe(&mut kept, &composite["within"])?);
    let stopped =
        reply["decision"] == "block" || reply["hookSpecificOutput"]["permissionDecision"] == "deny";
    if composite["command"]["hook_event_name"] == "Stop" {
        kept.held_open = stopped;
    }
    if !stopped || composite["command"]["hook_event_name"] == "PreToolUse" {
        // A call Claude Code denies still ends, as a failure, for the mod.
        let ended = denied(&composite["within"]).filter(|_| stopped);
        events.extend(observe(
            &mut kept,
            &ended.unwrap_or_else(|| composite["after"].clone()),
        )?);
    }
    if !events.is_empty() {
        crate::yard::serve::record_held(&home, &events);
    }
    kept.events.extend(events);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, serde_json::to_vec(&kept).unwrap()).unwrap();
    Ok(reply)
}

/// The failed end the mod observes of each tool call started `within` a hook that denied it.
fn denied(within: &Value) -> Option<Value> {
    let starts = within
        .as_array()?
        .iter()
        .filter(|start| start["kind"] == "tool.start");
    let ends = starts.map(|start| {
        let mut end = start.clone();
        end["kind"] = json!("tool.end");
        end.as_object_mut().unwrap().remove("input");
        end["failed"] = json!(true);
        end
    });
    Some(Value::Array(ends.collect()))
}

/// The events the mod's `observations` come to, each given the next id of the session's.
fn observe(kept: &mut Kept, observations: &Value) -> Result<Vec<Value>, String> {
    let observations = observations.as_array().cloned().unwrap_or_default();
    if observations.is_empty() {
        return Ok(Vec::new());
    }
    // An observation that names its id is one the mod sends again.
    let identified = observations.into_iter().map(|mut observation| {
        if observation["id"].is_null() {
            kept.observed += 1;
            observation["id"] = json!(format!("observed-{}", kept.observed));
        }
        observation
    });
    let batch = json!({"version": 1, "observations": identified.collect::<Vec<_>>()});
    claude::observed(batch)
}

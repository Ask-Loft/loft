//! Each native hook as an observation for the Yard translator: what Codex's event, tool and field
//! names say, in Yard's terms. Codex runs `apply_patch` as a tool of its own or, as Codex 0.164 does, as a shell
//! command whose heredoc holds the patch.

use serde_json::Value;

use super::hook::{Hook, HookKind};
use crate::yard::hosts::translator::{Edit, Ended, Moment, Observation, Tool, Work};
use crate::yard::session::consult::{commands_of, patched, runs_in};

/// The tool that runs shell commands.
const SHELL: &str = "Bash";

/// The tool, and the shell program, that edits files by a patch.
const PATCH: &str = "apply_patch";

/// What `hook` reports, where the adapter translates it: usage is accounted for apart.
pub fn observation(hook: &Hook) -> Option<Observation<'_>> {
    let raw = &hook.0;
    let tool = Tool::new(raw["tool_name"].as_str(), raw["tool_use_id"].as_str());
    let moment = match hook.kind() {
        HookKind::SessionStart => Moment::SessionStart,
        HookKind::SessionEnd => Moment::SessionEnd,
        HookKind::UserPromptSubmit => Moment::TurnStart,
        HookKind::Stop => Moment::TurnEnd,
        HookKind::Interrupt => Moment::TurnInterrupted,
        HookKind::SubagentStart => Moment::SubagentStart,
        HookKind::SubagentStop => Moment::SubagentEnd,
        HookKind::PostCompact => Moment::Compaction,
        HookKind::PreToolUse => Moment::ToolStart(tool, work(hook)),
        HookKind::PostToolUse => {
            let ended = Ended {
                failed: failed(&raw["tool_response"]),
                shell: tool.name() == Some(SHELL),
            };
            Moment::ToolEnd(tool, ended)
        }
        HookKind::PostModelRequest | HookKind::Other => return None,
    };
    Some(Observation {
        scene: hook.scene(),
        turn: raw["turn_id"].as_str(),
        planning: raw["permission_mode"].as_str().map(|mode| mode == "plan"),
        at: None,
        kept_going: None,
        guarded: true,
        model: None,
        usage: None,
        moment,
    })
}

/// Whether a tool's `response` says that its call failed.
fn failed(response: &Value) -> Option<bool> {
    match response["exit_code"].as_i64() {
        Some(code) => Some(code != 0),
        None => response["isError"].as_bool(),
    }
}

/// What the tool call `hook` starts sets out to do, by the tool's name and its input.
fn work(hook: &Hook) -> Work {
    let Some(text) = input_text(&hook.0["tool_input"]) else {
        return Work::Other;
    };
    let dir = hook.scene().real_dir();
    let edit = |from| Edit {
        paths: patched(text),
        from,
    };
    match hook.0["tool_name"].as_str() {
        Some(SHELL) => {
            let commands = commands_of(text);
            let patch = runs_in(&commands, &dir, PATCH).map(edit);
            Work::Shell {
                commands,
                from: None,
                patch,
            }
        }
        Some(PATCH) => Work::Edit(edit(dir)),
        _ => Work::Other,
    }
}

/// The text of the tool's input that holds its command or its patch.
fn input_text(input: &Value) -> Option<&str> {
    input.as_str().or_else(|| {
        ["command", "input", "patch"]
            .iter()
            .find_map(|field| input[field].as_str())
    })
}

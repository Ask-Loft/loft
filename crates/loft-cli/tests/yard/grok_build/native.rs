//! The native objects of a conversation past its start, as each client sends them: the Agents
//! Window by the fields its hook documentation and its own code name, and the Terminal UI as the
//! contract with the real client finds them. Each holds private words where the client would.

use serde_json::{Value, json};

use super::{SECRET, TERMINAL, WINDOW, root, terminal, window};
use crate::common::yard::Yard;
pub use crate::common::yard::events::merged;

/// A local client of Grok Build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    Window,
    Terminal,
}

/// The Terminal UI's name for the end of a turn the person interrupted.
pub const INTERRUPTED: &str = "stop_cancelled";

pub const BOTH: [Client; 2] = [Client::Window, Client::Terminal];

/// A tool call, in no client's words: a shell command, or a file by its path.
#[derive(Clone, Copy, Debug)]
pub enum Tool<'a> {
    Runs(&'a str),
    Writes(&'a str),
    Replaces(&'a str),
    Deletes(&'a str),
    Reads(&'a str),
    /// A search of the web, which no guard but the pause of an Assembly judges.
    Searches(&'a str),
}

impl Client {
    pub const fn host(self) -> &'static str {
        match self {
            Self::Window => WINDOW,
            Self::Terminal => TERMINAL,
        }
    }

    /// The object of a new session.
    pub fn start(self, yard: &Yard, session: &str) -> Value {
        match self {
            Self::Window => window(yard, session),
            Self::Terminal => terminal(yard, session),
        }
    }

    /// The object of the event the clients call `names`, the Agents Window's name first.
    fn event(self, yard: &Yard, session: &str, names: [&str; 2]) -> Value {
        match self {
            Self::Window => json!({
                "hook_event_name": names[0],
                "conversation_id": session,
                "session_id": session,
                "generation_id": "turn-one",
                "model": "a-model",
                "cursor_version": "3.35.11",
                "workspace_roots": [root(yard)],
                "user_email": format!("{SECRET}@example.com"),
                "transcript_path": null,
            }),
            Self::Terminal => {
                let pascal = names[1].split('_').map(|word| {
                    let (first, rest) = word.split_at(1);
                    first.to_ascii_uppercase() + rest
                });
                json!({
                    "hookEventName": names[1],
                    "hook_event_name": pascal.collect::<String>(),
                    "sessionId": session,
                    "session_id": session,
                    "cwd": root(yard),
                    "workspaceRoot": root(yard),
                    "timestamp": "2026-01-01T00:00:00.000000+00:00",
                    "permissionMode": "default",
                })
            }
        }
    }

    /// The person's prompt, which starts the turn `turn`.
    pub fn prompt(self, yard: &Yard, session: &str, turn: &str) -> Value {
        let hook = self.event(yard, session, ["beforeSubmitPrompt", "user_prompt_submit"]);
        merged(hook, &json!({ self.turn(): turn, "prompt": SECRET }))
    }

    /// The field that names a turn.
    pub const fn turn(self) -> &'static str {
        match self {
            Self::Window => "generation_id",
            Self::Terminal => "promptId",
        }
    }

    /// The end of the turn `turn`.
    pub fn stop(self, yard: &Yard, session: &str, turn: &str) -> Value {
        let hook = self.event(yard, session, ["stop", "stop"]);
        let more = match self {
            Self::Window => json!({"status": "completed", "loop_count": 0}),
            Self::Terminal => json!({"reason": "end_turn", "lastAssistantMessage": SECRET}),
        };
        merged(merged(hook, &more), &json!({ self.turn(): turn }))
    }

    /// The end of the turn `turn`, which the person interrupted.
    pub fn interrupted(self, yard: &Yard, session: &str, turn: &str) -> Value {
        match self {
            Self::Window => merged(
                self.stop(yard, session, turn),
                &json!({"status": "aborted"}),
            ),
            Self::Terminal => {
                let hook = self.event(yard, session, ["", INTERRUPTED]);
                merged(hook, &json!({ self.turn(): turn }))
            }
        }
    }

    pub fn session_end(self, yard: &Yard, session: &str) -> Value {
        let hook = self.event(yard, session, ["sessionEnd", "session_end"]);
        let more = match self {
            Self::Window => json!({"reason": "user_close", "is_background_agent": false}),
            Self::Terminal => json!({"reason": "shutdown"}),
        };
        merged(hook, &more)
    }

    /// The client's name of `tool` and its input.
    fn tool(self, tool: Tool) -> (&'static str, Value) {
        let file = |path| json!({ "file_path": path, "content": SECRET });
        match (self, tool) {
            (Self::Window, Tool::Runs(line)) => ("Shell", json!({"command": line, "cwd": ""})),
            (Self::Window, Tool::Writes(path)) => ("Write", file(path)),
            (Self::Window, Tool::Replaces(path)) => ("StrReplace", file(path)),
            (Self::Window, Tool::Reads(path)) => ("Read", json!({ "file_path": path })),
            (Self::Window, Tool::Searches(words)) => ("WebSearch", json!({ "query": words })),
            (Self::Terminal, Tool::Searches(words)) => ("web_search", json!({ "query": words })),
            (_, Tool::Deletes(path)) => ("Delete", json!({ "file_path": path })),
            (Self::Terminal, Tool::Runs(line)) => (
                "run_terminal_command",
                json!({"command": line, "description": SECRET}),
            ),
            (Self::Terminal, Tool::Writes(path)) => ("write", file(path)),
            (Self::Terminal, Tool::Replaces(path)) => ("search_replace", file(path)),
            (Self::Terminal, Tool::Reads(path)) => ("read_file", json!({ "target_file": path })),
        }
    }

    /// `hook` as one of the call `call` of `tool`.
    fn calling(self, hook: Value, call: &str, tool: Tool) -> Value {
        let (name, input) = self.tool(tool);
        let snake = json!({"tool_name": name, "tool_input": input, "tool_use_id": call});
        let hook = merged(hook, &snake);
        match self {
            Self::Window => hook,
            Self::Terminal => {
                let camel = json!({"toolName": name, "toolInput": input, "toolUseId": call,
                    "toolInputTruncated": false});
                merged(hook, &camel)
            }
        }
    }

    /// The call `call` of `tool`, about to run.
    pub fn begins(self, yard: &Yard, session: &str, call: &str, tool: Tool) -> Value {
        let hook = self.event(yard, session, ["preToolUse", "pre_tool_use"]);
        self.calling(hook, call, tool)
    }

    /// The call `call` of `tool` that ran, and whether it `failed`, as the client tells it: a
    /// shell command of the Terminal UI that exits with another code than 0 is one that ran.
    pub fn ends(self, yard: &Yard, session: &str, call: &str, tool: Tool, failed: bool) -> Value {
        let ran = !failed || matches!((self, tool), (Self::Terminal, Tool::Runs(_)));
        let names = if ran {
            ["postToolUse", "post_tool_use"]
        } else {
            ["postToolUseFailure", "post_tool_use_failure"]
        };
        let hook = self.calling(self.event(yard, session, names), call, tool);
        let code = i32::from(failed);
        let gave = match (self, ran) {
            (Self::Window, true) => {
                let output = json!({"output": SECRET, "exitCode": code}).to_string();
                json!({"tool_output": output, "duration": 5})
            }
            (Self::Window, false) => {
                json!({"error_message": SECRET, "failure_type": "error", "is_interrupt": false})
            }
            (Self::Terminal, true) if matches!(tool, Tool::Runs(_)) => {
                let result = json!({"output": SECRET, "exit_code": code});
                json!({"toolResult": result, "tool_response": result})
            }
            (Self::Terminal, true) => json!({"toolResult": SECRET, "tool_response": SECRET}),
            (Self::Terminal, false) => json!({ "error": SECRET }),
        };
        merged(hook, &gave)
    }

    /// The reply that lets a call go on.
    pub fn allowed(self) -> Value {
        match self {
            Self::Window => json!({"permission": "allow"}),
            Self::Terminal => json!({}),
        }
    }

    /// The words `reply` refuses a call in, held to the one shape the client takes a refusal in.
    pub fn refusal(self, reply: &Value) -> String {
        let field = match self {
            Self::Window => "user_message",
            Self::Terminal => "reason",
        };
        let said = reply[field].as_str();
        let said = said.unwrap_or_else(|| panic!("no refusal: {reply}"));
        let whole = match self {
            Self::Window => {
                json!({"permission": "deny", "user_message": said, "agent_message": said})
            }
            Self::Terminal => json!({"decision": "deny", "reason": said}),
        };
        assert_eq!(reply, &whole);
        said.to_owned()
    }
}

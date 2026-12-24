//! The native objects of a Copilot session past its start, as each local client sends them: those of
//! `captured.json`, which hold private words where the client gives the person's or the agent's, with
//! the call or the words a test needs. The failure of a tool is built as the runtime's own types give
//! it, since neither client was seen to send one.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{HOST, reply, root, with};
use crate::common::yard::Yard;
use crate::common::yard::events::merged;
use crate::yard::grok_build::native::Tool;
use crate::yard::grok_build::{self, SECRET, queued};

/// The two local clients, by the names and versions `captured.json` gives them.
pub const CLIENTS: [Client; 2] = [
    Client("GitHub Copilot CLI 1.0.129"),
    Client("Copilot target of VS Code 1.151.1"),
];

/// Each level the guards act at, with a client: the two send one object but for the end's reason.
pub const LEVELS: [(Client, &str); 3] = [
    (CLIENTS[0], "record"),
    (CLIENTS[1], "warn"),
    (CLIENTS[0], "enforce"),
];

/// The commit of `spec/` and code that a guard refuses.
pub const COMMIT: Tool = Tool::Runs(grok_build::COMMIT);

/// A client whose hooks the runtime runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Client(&'static str);

/// What each client sent of session `session` in the scratch tree, by the client's name and version.
pub fn captured(yard: &Yard, session: &str) -> BTreeMap<String, Vec<Value>> {
    let text = include_str!("captured.json").replace("SESSION", session);
    // A path is written as JSON writes it, whose quotes the text holds already.
    let dir = json!(root(yard)).to_string();
    serde_json::from_str(&text.replace("CWD", dir.trim_matches('"'))).unwrap()
}

impl Client {
    /// The object the client sent for the event `name`, the call of `tool` where it is one's.
    fn sent(self, yard: &Yard, session: &str, name: &str, tool: Option<&str>) -> Value {
        let sent = captured(yard, session).remove(self.0).unwrap();
        let named = |hook: &Value| {
            hook["hook_event_name"] == name && tool.is_none_or(|tool| hook["tool_name"] == tool)
        };
        sent.into_iter().find(named).unwrap()
    }

    pub fn start(self, yard: &Yard, session: &str) -> Value {
        self.sent(yard, session, "SessionStart", None)
    }

    /// The person's prompt `words`, sent at the second `at`.
    pub fn prompt(self, yard: &Yard, session: &str, at: u8, words: &str) -> Value {
        let more = json!({"prompt": words, "timestamp": time(at)});
        merged(self.sent(yard, session, "UserPromptSubmit", None), &more)
    }

    pub fn stop(self, yard: &Yard, session: &str) -> Value {
        self.sent(yard, session, "Stop", None)
    }

    pub fn session_end(self, yard: &Yard, session: &str) -> Value {
        self.sent(yard, session, "SessionEnd", None)
    }

    /// The call `call` of `tool`, about to run.
    pub fn begins(self, yard: &Yard, session: &str, call: &str, tool: Tool) -> Value {
        let (name, input) = match tool {
            Tool::Runs(line) => ("Bash", json!({ "command": line })),
            Tool::Writes(path) => ("Write", json!({ "path": path })),
            Tool::Replaces(path) => ("Edit", json!({ "path": path })),
            Tool::Searches(words) => {
                let hook = self.sent(yard, session, "PreToolUse", Some("Bash"));
                let other = json!({"tool_name": "a_tool", "tool_input": {"query": words}});
                return merged(hook, &merged(other, &json!({ "tool_use_id": call })));
            }
            Tool::Deletes(_) | Tool::Reads(_) => panic!("no tool of the runtime was seen to"),
        };
        let hook = self.sent(yard, session, "PreToolUse", Some(name));
        let input = merged(hook["tool_input"].clone(), &input);
        merged(hook, &json!({"tool_use_id": call, "tool_input": input}))
    }

    /// The call `call` of `tool` that ran, whose result the client gave as its success, with `more`
    /// in it.
    pub fn ran(
        self,
        yard: &Yard,
        session: &str,
        (call, tool): (&str, Tool),
        more: &Value,
    ) -> Value {
        let hook = self.sent(yard, session, "PostToolUse", None);
        let result = merged(hook["tool_result"].clone(), more);
        let begun = self.begins(yard, session, call, tool);
        let own = json!({"tool_name": begun["tool_name"], "tool_input": begun["tool_input"],
            "tool_use_id": call, "tool_result": result});
        merged(hook, &own)
    }

    /// The call `call` of `tool` that the client tells of as failed.
    pub fn failed(self, yard: &Yard, session: &str, call: &str, tool: Tool) -> Value {
        let hook = self.ran(yard, session, (call, tool), &json!({}));
        let own = [
            ("hook_event_name", Some(json!("PostToolUseFailure"))),
            ("tool_result", None),
            ("error", Some(json!(format!("{SECRET} exit code 0")))),
        ];
        with(hook, &own)
    }
}

/// The time at the second `at`, as the runtime writes it.
pub fn time(at: u8) -> String {
    moment(at, 0)
}

/// The time `millis` after the second `at`, as the runtime writes it.
pub fn moment(at: u8, millis: u16) -> String {
    format!("2026-01-01T00:00:{at:02}.{millis:03}Z")
}

/// The events of session `s2` that wait for a page server.
pub fn waiting(yard: &Yard) -> Vec<Value> {
    queued(yard, HOST, "s2")
}

/// Runs each of `hooks`, which are all answered with nothing.
pub fn all(yard: &Yard, hooks: &[Value]) {
    for hook in hooks {
        assert_eq!(reply(yard, hook), json!({}), "{hook}");
    }
}

/// The words `reply` refuses a call in, held to the one shape the runtime takes a refusal in.
pub fn refusal(reply: &Value) -> String {
    let words = reply["permissionDecisionReason"].as_str();
    let words = words.unwrap_or_else(|| panic!("no refusal: {reply}"));
    let whole = json!({"permissionDecision": "deny", "permissionDecisionReason": words});
    assert_eq!(reply, &whole);
    words.to_owned()
}

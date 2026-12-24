//! Work an agent hands to another: a task assigned to a subagent, and a T3 delegate, whose session
//! T3 Code starts for an agent of any of the three hosts, in any of them.

mod assigned;
mod files;
mod launches;
mod links;
mod placed;
mod summed;

use serde_json::{Value, json};

use crate::common::yard::claude::{hook as claude_hook, input};
use crate::common::yard::events::merged;
use crate::common::yard::{EPOCH_TEXT, Yard};
use crate::yard::codex::{event as codex_event, hook as codex_hook};
use crate::yard::grok_build::native::{Client, Tool};
use crate::yard::grok_build::reply;

/// The task of a launch, which nothing kept of it may hold.
pub const TASK: &str = "Read the shelf code and say what it does.\n\nChange nothing.";

/// The line T3 Code opens an agent's message with.
const SENDER: &str = "[T3 Code: the agent in T3 thread \"7c1b\" sent this message, not the user.]";

/// A host whose adapter hears launches and first prompts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Claude,
    Codex,
    Grok(Client),
}

pub const HOSTS: [Host; 4] = [
    Host::Claude,
    Host::Codex,
    Host::Grok(Client::Window),
    Host::Grok(Client::Terminal),
];

/// The first prompt T3 Code gives a child whose launcher gave it `task` and the role `review`.
pub fn sent(task: &str) -> String {
    format!("{SENDER}\n\nAct as the review sub-agent for this task.\n\n{task}")
}

impl Host {
    /// The host's name in Yard's records.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude-code",
            Self::Codex => "codex",
            Self::Grok(client) => client.host(),
        }
    }

    /// The main agent of `session` as a record names it.
    pub fn main(self, session: &str) -> Value {
        json!({"host": self.name(), "session": session})
    }

    /// The key of `session` in the machine's records.
    pub fn key(self, session: &str) -> String {
        match self {
            Self::Claude => session.to_owned(),
            _ => format!("{}~{session}", self.name()),
        }
    }

    /// The host's name for `delegate_task`, by the name it gives T3 Code's tool server.
    fn tool(self) -> &'static str {
        match self {
            Self::Claude => "mcp__t3-code__delegate_task",
            Self::Codex => "mcp__t3_code_direct__delegate_task",
            Self::Grok(_) => "MCP:delegate_task",
        }
    }

    /// Runs the host's hook on `native`, and gives what it answers.
    pub fn hears(self, yard: &Yard, native: &Value) -> Value {
        match self {
            Self::Claude => claude_hook(yard, native, None)["hookOutput"].clone(),
            Self::Codex => codex_hook(yard, native),
            Self::Grok(_) => reply(yard, native),
        }
    }

    /// The start of `session`.
    pub fn starts(self, yard: &Yard, session: &str) -> Value {
        match self {
            Self::Claude => merged(
                input(yard, "SessionStart", session),
                &json!({"source": "startup"}),
            ),
            Self::Codex => merged(
                codex_event(yard, "SessionStart"),
                &json!({"session_id": session, "source": "startup"}),
            ),
            Self::Grok(client) => client.start(yard, session),
        }
    }

    /// The prompt `text` of `session`, which starts the turn `turn`.
    pub fn prompts(self, yard: &Yard, session: &str, turn: &str, text: &str) -> Value {
        match self {
            Self::Claude => merged(
                input(yard, "UserPromptSubmit", session),
                &json!({ "prompt": text }),
            ),
            Self::Codex => merged(
                codex_event(yard, "UserPromptSubmit"),
                &json!({"session_id": session, "turn_id": turn, "prompt": text}),
            ),
            Self::Grok(client) => merged(
                client.prompt(yard, session, turn),
                &json!({ "prompt": text }),
            ),
        }
    }

    /// The call `call` of `delegate_task` in `session`, about to launch a child of the role
    /// `review` with `task`.
    pub fn launches(self, yard: &Yard, session: &str, call: &str, task: &str) -> Value {
        let asked = json!({"mode": "wait", "role": "review", "task": task});
        self.calls(yard, session, call, &asked)
    }

    fn calls(self, yard: &Yard, session: &str, call: &str, asked: &Value) -> Value {
        let called = json!({"tool_name": self.tool(), "tool_input": asked, "tool_use_id": call});
        match self {
            Self::Claude => merged(input(yard, "PreToolUse", session), &called),
            Self::Codex => merged(
                merged(codex_event(yard, "PreToolUse"), &called),
                &json!({ "session_id": session }),
            ),
            Self::Grok(client) => {
                let begins = client.begins(yard, session, call, Tool::Searches(""));
                self.renamed(client, begins, asked)
            }
        }
    }

    /// A Grok Build tool hook as one of `delegate_task` with the input `asked`.
    fn renamed(self, client: Client, hook: Value, asked: &Value) -> Value {
        let hook = merged(
            hook,
            &json!({"tool_name": self.tool(), "tool_input": asked}),
        );
        match client {
            Client::Window => hook,
            Client::Terminal => merged(hook, &json!({"toolName": self.tool(), "toolInput": asked})),
        }
    }

    /// Starts `session` and has it hear its first prompt.
    pub fn begins(self, yard: &Yard, session: &str, text: &str) {
        self.hears(yard, &self.starts(yard, session));
        self.hears(yard, &self.prompts(yard, session, "t1", text));
    }
}

/// Has the Claude Code session `s1` launch a child with [`TASK`] by its call `call`.
pub fn claude_launches(yard: &Yard, call: &str) {
    Host::Claude.hears(yard, &Host::Claude.launches(yard, "s1", call, TASK));
}

/// The launches the machine keeps, none where it holds no such file.
pub fn launches(yard: &Yard) -> Vec<Value> {
    let kept = delegates(yard)["launches"].clone();
    kept.as_array().cloned().unwrap_or_default()
}

/// What `~/.yard/delegates.json` holds, null where it is not there.
pub fn delegates(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/delegates.json");
    std::fs::read(path).map_or(Value::Null, |held| serde_json::from_slice(&held).unwrap())
}

/// The link of `host`'s `session`, null where it has none.
pub fn link(yard: &Yard, host: Host, session: &str) -> Value {
    delegates(yard)["links"][host.key(session)].clone()
}

/// Links `host`'s `session` to `launcher`, `"unknown"` or an agent, which launched it from `dir`
/// with the role `review`, as its first prompt would.
pub fn linked(yard: &Yard, (host, session): (Host, &str), launcher: &Value, dir: &str) {
    let mut held = delegates(yard);
    if held.is_null() {
        held = json!({"links": {}});
    }
    held["links"][host.key(session)] =
        json!({"launcher": launcher, "role": "review", "dir": dir, "at": EPOCH_TEXT});
    let home = yard.scratch.home().join(".yard");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("delegates.json"), held.to_string()).unwrap();
}

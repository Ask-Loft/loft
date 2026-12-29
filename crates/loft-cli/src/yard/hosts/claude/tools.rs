//! What the Yard home keeps of a session's sight of the Loft mod's Yard tools, in the session's
//! file under `~/.yard/claude/activity/` and nowhere in the working tree: the mod's record that it
//! registered them in the session, which `loft yard claude hook --registered` writes once a
//! session, and the session's first call of one of them, which the command hooks hear.
//! `loft yard doctor --session` reads both ([`seen`]).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use yardlog::Time;
use yardlog::actor::act::CLAUDE_CODE;
use yardlog::actor::identity::is_session_id;

use super::store::{ACTIVITY, Store};

/// How the Loft mod's names of Yard's tools begin: `mcp__`, the mod's plugin, `loft`, and the
/// tools' own names, which begin with `yard_`.
const PREFIX: &str = "mcp__loft__yard_";

/// The longest name of a tool kept.
const LONGEST: usize = 128;

/// What a session's file keeps of its sight of Yard's tools.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sight {
    #[serde(skip_serializing_if = "Option::is_none")]
    registered: Option<Registered>,
    #[serde(skip_serializing_if = "Option::is_none")]
    called: Option<Called>,
}

/// The mod's record that it registered Yard's tools in a session.
#[derive(Serialize, Deserialize)]
pub struct Registered {
    host: String,
    session: String,
    tools: Vec<String>,
    at: String,
}

/// A session's first call of one of Yard's tools.
#[derive(Serialize, Deserialize)]
struct Called {
    tool: String,
    at: String,
}

impl Sight {
    /// Keeps the mod's registration of Yard's tools, unless one is kept already.
    pub fn register(&mut self, registered: Registered) {
        self.registered.get_or_insert(registered);
    }

    /// Keeps the call of `tool` at `at` where it is one of Yard's tools and the first the session
    /// made.
    pub fn heard(&mut self, tool: Option<&str>, at: Time) {
        let Some(tool) = tool.filter(|tool| is_yard_tool(tool)) else {
            return;
        };
        self.called.get_or_insert_with(|| Called {
            tool: tool.to_owned(),
            at: at.to_string(),
        });
    }
}

/// What the Yard home says of a session's sight of Yard's tools.
pub enum Seen {
    /// The session called the tool named.
    Called(String),
    /// The mod registered the tools named, and the session called none of them.
    Registered(Vec<String>),
    /// Nothing of the session is kept.
    Unknown,
}

/// What the Yard home keeps of the sight of Yard's tools of `session`, a session id.
pub fn seen(session: &str) -> Seen {
    let Some(store) = Store::of_home().filter(|_| is_session_id(session)) else {
        return Seen::Unknown;
    };
    let sight: Sight = Store::peek_at(&store.of_session(ACTIVITY, session));
    match sight {
        Sight {
            called: Some(called),
            ..
        } => Seen::Called(called.tool),
        Sight {
            registered: Some(registered),
            ..
        } => Seen::Registered(registered.tools),
        Sight { .. } => Seen::Unknown,
    }
}

impl Registered {
    /// The mod's registration at `at` of Yard's tools in a session, as the object `{session,
    /// tools}` `given` names them.
    pub fn read(given: &Value, at: Time) -> Result<Self, String> {
        let session = given["session"]
            .as_str()
            .filter(|session| is_session_id(session))
            .ok_or_else(|| format!("`session` is no session id: {}", given["session"]))?;
        let tools = names(&given["tools"])
            .ok_or_else(|| format!("`tools` names none of Yard's tools: {}", given["tools"]))?;
        Ok(Self {
            host: CLAUDE_CODE.to_owned(),
            session: session.to_owned(),
            tools,
            at: at.to_string(),
        })
    }

    /// The session the tools were registered in.
    pub fn session(&self) -> &str {
        &self.session
    }
}

/// The names of Yard's tools `value` lists, where it lists one at least and nothing else.
fn names(value: &Value) -> Option<Vec<String>> {
    let names: Vec<String> = (value.as_array()?.iter())
        .map(|name| name.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    (!names.is_empty() && names.iter().all(|name| is_yard_tool(name))).then_some(names)
}

/// Whether `name` names one of Yard's tools as the Loft mod registers them.
fn is_yard_tool(name: &str) -> bool {
    name.starts_with(PREFIX) && name.len() <= LONGEST
}

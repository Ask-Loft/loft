//! One hook object of Claude Code's, as `loft yard claude hook` reads it: the session and the
//! directory it names, checked before anything is read or written for it, and the agent it
//! names where a subagent runs it.

use std::path::{Path, PathBuf};

use serde_json::Value;
use yardlog::Time;
use yardlog::identity::is_session_id;

use crate::yard::args::Runner;

/// The type a subagent is named by where its hook names none, as the Loft mod names it.
const SUBAGENT: &str = "subagent";

pub struct Hook {
    raw: Value,
    session: String,
    dir: PathBuf,
}

impl Hook {
    /// `raw` as a hook, refused where it names no event, a session that is no session id, a
    /// directory that is not absolute or a subagent that is no id.
    pub fn read(raw: Value) -> Result<Self, String> {
        if raw["hook_event_name"].as_str().is_none_or(str::is_empty) {
            return Err("the hook names no `hook_event_name`".to_owned());
        }
        let session = raw["session_id"].as_str().unwrap_or_default().to_owned();
        if !is_session_id(&session) {
            return Err(format!(
                "`session_id` is no session id: {}",
                raw["session_id"]
            ));
        }
        let dir = PathBuf::from(raw["cwd"].as_str().unwrap_or_default());
        if !dir.is_absolute() {
            return Err(format!("`cwd` is no absolute directory: {}", raw["cwd"]));
        }
        if raw.get("agent_id").is_some()
            && raw["agent_id"].as_str().is_none_or(|id| !is_session_id(id))
        {
            return Err(format!("`agent_id` is no agent id: {}", raw["agent_id"]));
        }
        Ok(Self { raw, session, dir })
    }

    /// The hook's event, such as `SessionStart`.
    pub fn event(&self) -> &str {
        self.raw["hook_event_name"].as_str().unwrap_or_default()
    }

    /// A text field of the hook, where it has one.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.raw[name].as_str()
    }

    /// The hook's whole object.
    pub const fn raw(&self) -> &Value {
        &self.raw
    }

    /// Whether a subagent runs the hook.
    pub fn is_subagent(&self) -> bool {
        self.field("agent_id").is_some()
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The agent that runs the hook, as a `loft yard` command names it.
    pub fn runner(&self) -> Runner {
        let agent = self.field("agent_id").map(ToOwned::to_owned);
        let agent_type = agent
            .as_ref()
            .map(|_| self.field("agent_type").unwrap_or(SUBAGENT).to_owned());
        Runner {
            host: yardlog::act::CLAUDE_CODE.to_owned(),
            session: Some(self.session.clone()),
            agent,
            agent_type,
            tree: None,
        }
    }

    /// The agent that runs the hook.
    pub fn agent(&self) -> yardlog::Agent {
        let host = yardlog::act::CLAUDE_CODE;
        match self.field("agent_id") {
            Some(id) => yardlog::Agent::sub_in(
                host,
                &self.session,
                id,
                self.field("agent_type").unwrap_or(SUBAGENT),
            ),
            None => yardlog::Agent::main_in(host, &self.session),
        }
    }

    /// An event of `kind` of the agent that runs the hook, at `at`: the main agent's, or one
    /// that names the subagent by its id and type.
    pub fn agent_event(&self, kind: &str, at: Time) -> Value {
        let mut event = self.main_event(kind, at);
        if let Some(id) = self.field("agent_id") {
            event["agent"] = serde_json::json!({
                "id": id,
                "type": self.field("agent_type").unwrap_or(SUBAGENT),
            });
        }
        event
    }

    /// An event of `kind` of the session's main agent at `at`, as the page server takes it: no
    /// agent, and nothing of the hook's words.
    pub fn main_event(&self, kind: &str, at: Time) -> Value {
        crate::yard::event::main_event(
            yardlog::act::CLAUDE_CODE,
            &self.session,
            &self.dir.display().to_string(),
            kind,
            at,
        )
    }
}

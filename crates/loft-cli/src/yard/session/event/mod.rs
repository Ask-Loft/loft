//! One event the mod posts, as the page server reads it. An event names its session, the
//! directory of the agent it happened in, its time, its agent (the main agent, or a subagent by
//! its id and type) and its kind, with what that kind carries: names, ids, times and counts, and
//! never what was said.

use std::fmt::Display;

use serde_json::Value;
use yardlog::Time;
use yardlog::actor::identity::is_session_id;

use super::consult::{Word, programs};
use super::event_ids::Receipt;
use crate::yard::home_json::strings;

pub use yardlog::session::totals::Who;
pub use yardlog::session::usage::Counts as Tokens;

/// The agent an event happened in: a subagent by the `id` and `type` its `agent` names, else the
/// main agent.
fn who(value: &Value) -> Who {
    match (value["id"].as_str(), value["type"].as_str()) {
        (Some(id), kind) => Who::Sub {
            id: id.to_owned(),
            kind: kind.unwrap_or_default().to_owned(),
        },
        _ => Who::Main,
    }
}

/// An event of `kind` of the main agent of `host`'s session `session` at `at`, in the directory
/// `dir`, as the page server takes it: no agent, and nothing of the host's words.
pub fn main_event(
    host: &str,
    session: &str,
    dir: &str,
    kind: &str,
    at: impl Display + Copy,
) -> Value {
    serde_json::json!({
        "session": session,
        "dir": dir,
        "at": at.to_string(),
        "host": host,
        "kind": kind,
    })
}

/// The agent a host's session and `who` name.
pub fn agent_of(host: &str, session: &str, who: &Who) -> yardlog::Agent {
    match who {
        Who::Main => yardlog::Agent::main_in(host, session),
        Who::Sub { id, kind } => yardlog::Agent::sub_in(host, session, id, kind),
    }
}

/// An event of `kind` of `agent` at `at`: its session's main agent's, or one that names the
/// subagent by its id and type.
pub fn agent_event(
    agent: &yardlog::Agent,
    dir: &str,
    kind: &str,
    at: impl Display + Copy,
) -> Value {
    let mut event = main_event(&agent.host, &agent.session, dir, kind, at);
    if let Some(sub) = &agent.subagent {
        event["agent"] = serde_json::json!({"id": sub.id, "type": sub.kind});
    }
    event
}

/// The `shell` event of `agent` in `dir` at `at`, for a shell command of an Assembly that runs
/// no declared check (the Feature "Record an Assembly's checks"): the programs `commands` run,
/// and nothing else of them.
pub fn shell_event(agent: &yardlog::Agent, dir: &str, commands: &[Vec<Word>], at: Time) -> Value {
    let mut event = agent_event(agent, dir, "shell", at);
    event["programs"] = serde_json::json!(programs(commands));
    event
}

/// A wire request's host: omitted fields retain the legacy identity; invalid fields do not.
pub fn host_in(value: &Value) -> Result<&str, &'static str> {
    let host = match value.get("host") {
        None => Some(yardlog::actor::act::CLAUDE_CODE),
        Some(host) => host.as_str(),
    };
    host.filter(|host| yardlog::actor::identity::SessionKey::names_host(host))
        .ok_or("the request names no valid host identifier")
}

/// An event, read and checked.
#[derive(Debug, Clone)]
pub struct Event {
    pub session: String,
    pub dir: String,
    pub at: Time,
    pub who: Who,
    pub kind: String,
    /// The agent host the session runs in.
    pub host: String,
    /// The event as it was posted, kept whole in the event log.
    pub posted: Value,
    pub adapter: Option<yardlog::session::adapter::Descriptor>,
    pub receipt: Option<Receipt>,
    tokens: Option<Tokens>,
}

/// The time an event gives, to the second: a fraction of a second, one digit or more, is dropped.
pub fn time(text: &str) -> Option<Time> {
    let whole = match (text.find('.'), text.strip_suffix('Z')) {
        (Some(dot), Some(body)) => {
            let fraction = body.get(dot + 1..).unwrap_or_default();
            if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            format!("{}Z", &text[..dot])
        }
        _ => text.to_owned(),
    };
    whole.parse().ok()
}

/// Whether `edits`, the classes of what a tool call edits, hold the specification.
pub fn names_spec(edits: &Value) -> bool {
    let classes = edits.as_array();
    classes.is_some_and(|classes| classes.iter().any(|class| class == "spec"))
}

impl Event {
    /// Reads `posted` as an event.
    ///
    /// # Errors
    ///
    /// It names no session that can name a file, no absolute directory, no time or no kind.
    pub fn read(posted: &Value) -> Result<Self, String> {
        let session = posted["session"]
            .as_str()
            .filter(|session| is_session_id(session))
            .ok_or("the event names no session id that can name a file")?;
        let dir = posted["dir"]
            .as_str()
            .filter(|dir| std::path::Path::new(dir).is_absolute())
            .ok_or("the event names no absolute directory")?;
        let at = posted["at"]
            .as_str()
            .and_then(time)
            .ok_or("the event gives no time in UTC")?;
        let kind = posted["kind"]
            .as_str()
            .filter(|kind| !kind.is_empty())
            .ok_or("the event names no kind")?;
        let host = host_in(posted)?;
        let adapter = posted
            .get("adapter")
            .map(yardlog::session::adapter::Descriptor::read)
            .transpose()
            .map_err(str::to_owned)?;
        let tokens = posted.get("tokens").map(Tokens::read);
        Ok(Self {
            session: session.to_owned(),
            dir: dir.to_owned(),
            at,
            who: who(&posted["agent"]),
            kind: kind.to_owned(),
            host: host.to_owned(),
            posted: posted.clone(),
            adapter,
            receipt: Receipt::read(posted)?,
            tokens,
        })
    }

    /// This session's storage identity, separate from its native identifier.
    pub fn session_key(&self) -> String {
        yardlog::actor::identity::session_key(&self.host, &self.session)
    }

    /// A model request's tokens, or a compaction's own request's.
    pub fn tokens(&self) -> Option<Tokens> {
        self.tokens
    }

    /// The model that answered a request.
    pub fn model(&self) -> String {
        self.posted["model"]
            .as_str()
            .unwrap_or("unknown")
            .to_owned()
    }

    /// Whether a request's event tells of a group of requests, whose tokens their host counts together
    /// and none of which it tells of by itself: one that names a `group` it does not describe does too.
    pub fn is_group(&self) -> bool {
        self.posted.get("group").is_some()
    }

    /// Whether it describes the group it tells of, as an adapter does that tells of a whole turn.
    pub fn describes_group(&self) -> bool {
        self.posted["group"].is_object()
    }

    /// How many model requests a request's event tells of: none where a group's host does not say.
    pub fn requests(&self) -> Option<u64> {
        match self.posted.get("group") {
            Some(group) => group["calls"].as_u64().filter(|calls| *calls > 0),
            None => Some(1),
        }
    }

    /// The tool call's id a tool call's start or end names.
    pub fn call(&self) -> Option<&str> {
        self.posted["call"].as_str()
    }

    /// The names of the `loft` subcommands a shell command's start runs.
    pub fn loft(&self) -> Vec<String> {
        strings(&self.posted["loft"])
    }

    /// The programs a `shell` event's command runs.
    pub fn programs(&self) -> Vec<String> {
        strings(&self.posted["programs"])
    }

    /// Whether a file edit's start edits a file under the tree's `spec/`: none for any other
    /// event.
    pub fn spec(&self) -> Option<bool> {
        self.posted["spec"].as_bool()
    }

    /// The agent the event names.
    pub fn agent(&self) -> yardlog::Agent {
        agent_of(&self.host, &self.session, &self.who)
    }

    /// Whether a tool call's start edits a file under the tree's `spec/`: a Claude Code edit that
    /// says so, or a call whose edited classes hold `spec`, as a Codex patch's do.
    pub fn edits_spec(&self) -> bool {
        self.spec() == Some(true) || names_spec(&self.posted["edits"])
    }

    /// Whether the session's agent made the event where it works: neither the person, as an
    /// approval's is, nor a write of Yard Log, whose directory is the tree written.
    pub fn made_where_it_works(&self) -> bool {
        !self.by_person() && !self.made_by_write()
    }

    /// Whether a tool call's end says it failed.
    pub fn failed(&self) -> Option<bool> {
        self.posted["failed"].as_bool()
    }

    /// Whether a write of Yard Log made the event, as a plan sent or a stage made active does,
    /// rather than the agent where it stands: its directory is the tree written, which is no sign
    /// of where the agent works.
    pub fn made_by_write(&self) -> bool {
        self.posted["via"] == "write"
    }

    /// Whether the person made the event, as an approval of a plan does, rather than the
    /// session: then it is no sign of the session's life or of where its agent works.
    pub fn by_person(&self) -> bool {
        self.posted["by"] == "person"
    }
}

#[cfg(test)]
mod usage_tests;

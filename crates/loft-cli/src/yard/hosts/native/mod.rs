//! What the providers of `loft yard hook` read, tell and keep alike, each of which decodes and answers
//! its own host's hooks: the fields of a native object ([`fields`]), the name of its event, the
//! directory it names, the words by which a prompt asks for Yard, and what an agent is told of its
//! caller; what a hook of the main agent [`report`]s; and the [`session`] that keeps it between hooks
//! and tells the page server. A host whose hooks each run and end keeps nothing between them that
//! could join the page server later, so a start joins it here. Every refusal is in fixed words, which
//! hold nothing of the object.

mod deadline;
pub mod fields;
pub mod report;
mod request;
pub mod session;
mod state;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use yardlog::Agent;

use super::translator::{self, CallIds, Provider};
use crate::yard::serve;

pub use deadline::{left, within};
pub use fields::{Fields, Result};
pub use request::{MOST, Request, counters, request_id};
pub use state::{Keeps, Kept};

/// Why a hook whose directory cannot be told is refused.
pub const UNPLACED: &str = "the hook names no absolute working directory that exists";

/// What an agent is told in place of a briefing that cannot be had. Why it cannot is left out: an
/// error may quote Yard Log or name a path.
pub const UNAVAILABLE: &str = "Yard is unavailable.";

/// The first line of the prompt by which the person asks for Yard.
const ASKED_BY: &str = "Use Yard";

/// The most characters an event's name holds.
const NAME: usize = 64;

/// The longest a session start waits for the page server to run: a host may end the hook after 5
/// seconds.
const JOIN_WITHIN: Duration = Duration::from_secs(3);

/// The provider of `host`, which a person calls `name` and whose shell calls find their session in
/// `session_variable`: its hooks tell of turns and tool calls ([`report::Event`]), and what else it keeps lets
/// the provider tell of model requests ([`Request`]).
pub const fn provider(
    host: &'static str,
    name: &'static str,
    session_variable: Option<&'static str>,
) -> Provider {
    Provider {
        host,
        name,
        session_variable,
        events: &[
            "turn.start",
            "turn.end",
            "request",
            "tool.start",
            "tool.end",
        ],
        usage: &["input", "cacheRead", "cacheWrite", "output"],
        native_questions: false,
        native_plans: false,
        task_mirroring: false,
        call_ids: CallIds::MayRecur,
    }
}

/// Whether `name` can name an event: a letter, then letters, digits, hyphens and underscores.
pub fn is_event_name(name: &str) -> bool {
    name.len() <= NAME
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// Whether the first line of `prompt` is exactly the words that ask for Yard.
pub fn asks(prompt: &str) -> bool {
    prompt.lines().next() == Some(ASKED_BY)
}

/// What an agent is told as its session starts while Yard Client waits for such a prompt.
pub fn waiting() -> String {
    translator::waiting(&format!(
        "a prompt whose first line is exactly `{ASKED_BY}`"
    ))
}

/// The absolute path `path` gives, as it is written.
pub fn absolute(path: &Value) -> Result<&Path> {
    let path = path.as_str().map(Path::new);
    path.filter(|path| path.is_absolute()).ok_or(UNPLACED)
}

/// The directory `path` by its real path, every link and `..` in it resolved.
pub fn real(path: &Path) -> Result<PathBuf> {
    let real = path.canonicalize().ok();
    real.filter(|real| real.is_dir() && real.to_str().is_some())
        .ok_or(UNPLACED)
}

/// `text` followed by the arguments that name `agent` to `loft yard`, the session joined to its
/// option, since an id may begin with a dash as an option does.
pub fn with_caller(text: &str, agent: &Agent) -> String {
    format!(
        "{text}\nYard caller: --host {} --session={}. Use these arguments for Yard commands.",
        agent.host, agent.session
    )
}

/// Joins the page server for `agent`, which works in `dir`, as far as it can within the time a
/// start has: the agent's Yard Log needs no page server. A deliberate stop stays in effect.
pub fn join(agent: &Agent, dir: &str, port: u16) {
    let _ = serve::join(agent, Path::new(dir), port, JOIN_WITHIN);
}

//! What the providers of `loft yard hook` read and tell alike, each of which decodes and answers its
//! own host's hooks: the fields of a native object, the name of its event, the directory it names,
//! the words by which a prompt asks for Yard, and what an agent is told of its caller. A host whose
//! hooks each run and end keeps nothing between them that could join the page server later, so a
//! start joins it here. Every refusal is in fixed words, which hold nothing of the object.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};
use yardlog::Agent;

use super::translator;
use crate::yard::serve;

pub type Fields = Map<String, Value>;

/// What is read of a hook, or why the hook is refused.
pub type Result<T> = std::result::Result<T, &'static str>;

/// Why a hook whose directory cannot be told is refused.
pub const UNPLACED: &str = "the hook names no absolute working directory that exists";

/// What an agent is told in place of a briefing that cannot be had. Why it cannot is left out: an
/// error may quote Yard Log or name a path.
pub const UNAVAILABLE: &str = "Yard is unavailable.";

/// The first line of the prompt by which the person asks for Yard.
const ASKED_BY: &str = "Use Yard";

/// The most characters an event's name holds.
const NAME: usize = 64;

/// The longest a session start waits for the page server to run: Grok Build's Terminal UI ends the
/// hook after 5 seconds.
const JOIN_WITHIN: Duration = Duration::from_secs(3);

/// The value `hook` gives under either of `names`, refused as `two` where it gives two.
pub fn one<'a>(hook: &'a Fields, names: [&str; 2], two: &'static str) -> Result<Option<&'a Value>> {
    match names.map(|name| hook.get(name)) {
        [Some(one), Some(other)] if one != other => Err(two),
        [one, other] => Ok(one.or(other)),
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

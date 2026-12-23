//! The link of a T3 delegate to its launcher (the Feature "Link a T3 delegate to its launcher"),
//! kept in `~/.yard/delegates.json`. An agent's call of T3 Code's `delegate_task` is kept as a
//! launch, by the length and the digest of its task and none of its words. The session whose
//! first prompt holds that task is linked to the agent; one whose first prompt T3 Code says an
//! agent sent, with a task no launch holds, is linked to a launcher that is not known.

mod prompt;

use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use yardlog::actor::identity::session_key;
use yardlog::{Agent, Delegate, Time};
use yardlog_store::home::{Home, HomeFile};

use crate::yard::caller::Continuations;
use crate::yard::failure::Failure;
use crate::yard::home_json;
pub use prompt::Prompt;

/// The tool by which an agent has T3 Code launch another, whatever name its host gives the tool's
/// server.
const DELEGATE_TASK: &str = "delegate_task";

/// How long a launch waits for its session, in seconds: 24 hours.
const WAITS: u64 = 24 * 60 * 60;

/// How long a link is kept, in seconds: 90 days, after which the next link drops it.
const KEPT: u64 = 90 * 24 * 60 * 60;

/// Whether the tool a host calls `name` is `delegate_task`, by the last part of the name, as in
/// `mcp__t3-code__delegate_task` and `MCP:delegate_task`.
pub fn launches(name: &str) -> bool {
    let server = name.strip_suffix(DELEGATE_TASK);
    server.is_some_and(|server| {
        server.is_empty() || server.ends_with(|end: char| !end.is_alphanumeric())
    })
}

/// What a call of `delegate_task` asks for: the task, and the role it gives the child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    task: String,
    role: Option<String>,
}

impl Launch {
    /// The launch the call of the tool `name` with `input` makes: none for another tool, or where
    /// the input holds no task. A host may give the input as an object, as the text of one, or
    /// with the tool's own arguments in a field of it.
    pub fn read(name: Option<&str>, input: &Value) -> Option<Self> {
        name.filter(|name| launches(name))?;
        Self::of(input)
    }

    fn of(input: &Value) -> Option<Self> {
        if let Some(text) = input.as_str() {
            let read: Value = serde_json::from_str(text).ok()?;
            return read.is_object().then(|| Self::of(&read))?;
        }
        let said = |field: &str| {
            let text = input[field].as_str().map(str::trim);
            text.filter(|text| !text.is_empty()).map(ToOwned::to_owned)
        };
        match said("task") {
            Some(task) => Some(Self {
                task,
                role: said("role"),
            }),
            None => Self::of(input.get("arguments")?),
        }
    }
}

/// Keeps the launch that `launcher`, in the real directory `dir`, makes at `at` by the tool call
/// `call`.
pub fn keep(
    home: &Home,
    (launcher, dir, call): (&Agent, &str, Option<&str>),
    launch: Launch,
    at: Time,
) -> Result<(), Failure> {
    let mut kept = Delegate {
        launcher: Some(launcher.clone()),
        role: launch.role,
    }
    .json();
    kept["dir"] = json!(dir);
    kept["at"] = json!(at.to_string());
    kept["length"] = json!(launch.task.len());
    kept["digest"] = json!(digest(&launch.task));
    if let Some(call) = call {
        kept["call"] = json!(call);
    }
    change(home, |file| {
        let waiting = file.launches();
        // A host may tell of one call twice.
        waiting.retain(|held| !(call.is_some() && is_call(held, launcher, call)));
        waiting.retain(|held| is_within(held, WAITS, at));
        waiting.push(kept);
        true
    })
}

/// Forgets the launch that the call `call` of `launcher`'s session made, since it launched nothing.
pub fn forget(home: &Home, launcher: &Agent, call: &str) -> Result<(), Failure> {
    change(home, |file| {
        let waiting = file.launches();
        let before = waiting.len();
        waiting.retain(|held| !is_call(held, launcher, Some(call)));
        waiting.len() != before
    })
}

/// Links `agent`, the main agent of a session whose `prompt` starts at `at`, to the launcher of the
/// earliest launch that holds the prompt's task, or where none does and the session is `served`, to
/// one that is not known; whether it is linked by this prompt. A prompt no agent sent links nothing,
/// and neither does one that is not the session's first, as `prompted` and the session's record
/// say.
pub fn link(
    home: &Home,
    agent: &Agent,
    (prompt, at): (&Prompt, Time),
    (served, prompted): (bool, bool),
) -> Result<bool, Failure> {
    if prompted || !is_first(home, agent)? {
        return Ok(false);
    }
    let launched = |file: &mut File| {
        let mut launches = file.launches().iter();
        launches.position(|held| {
            is_within(held, WAITS, at) && Delegate::read(held).is_some() && holds(prompt, held)
        })
    };
    // Looked at first, since a change makes the directory it is kept in.
    let mut kept = File::read(home.read(HomeFile::Delegates)?.as_deref());
    if !served && launched(&mut kept).is_none() {
        return Ok(false);
    }
    let session = session_key(&agent.host, &agent.session);
    let mut linked = false;
    change(home, |file| {
        if file.links().contains_key(&session) {
            return false;
        }
        let launch = launched(file).map(|found| file.launches().remove(found));
        let link = match launch {
            Some(launch) => {
                let mut link = Delegate::read(&launch).map_or(Value::Null, |known| known.json());
                link["dir"] = launch["dir"].clone();
                link
            }
            None if served && prompt.names_a_sender() => Delegate {
                launcher: None,
                role: prompt.role().map(ToOwned::to_owned),
            }
            .json(),
            None => return false,
        };
        linked = true;
        file.links().retain(|_, held| is_within(held, KEPT, at));
        file.links().insert(session, with_time(link, at));
        true
    })?;
    Ok(linked)
}

/// Whether the session of `agent`, or one it continues, is linked to a launcher that is known, whose
/// session was served as it made the launch.
pub fn is_launched(home: &Home, agent: &Agent) -> bool {
    launcher(home, agent).is_some()
}

/// The launcher of `agent`'s session's main agent, where that is a T3 delegate and its launcher is
/// known, with the real directory it made the launch in.
pub fn launcher(home: &Home, agent: &Agent) -> Option<(Agent, String)> {
    let links = home.read(HomeFile::Delegates).ok()??;
    let links = home_json::object(Some(&links));
    let continuations = Continuations::read(Some(home)).ok()?;
    let earlier = continuations.chain(&agent.host, &agent.session);
    let link = std::iter::once(&agent.session)
        .chain(&earlier)
        .find_map(|session| {
            let key = session_key(&agent.host, session);
            links.get("links")?.get(&key)
        })?;
    let dir = link["dir"].as_str().unwrap_or_default().to_owned();
    Some((Delegate::read(link)?.launcher?, dir))
}

/// Whether the prompt that starts now is the first of `agent`'s session: it continues no other, and
/// its event log tells of no turn but the one that starts, which the host may have told of already.
fn is_first(home: &Home, agent: &Agent) -> Result<bool, Failure> {
    let continuations = Continuations::read(Some(home))?;
    if !continuations.chain(&agent.host, &agent.session).is_empty() {
        return Ok(false);
    }
    let session = session_key(&agent.host, &agent.session);
    let log = home.read_events(&session)?.unwrap_or_default();
    let mut starts = 0;
    for line in log.split(|byte| *byte == b'\n') {
        let event: Value = serde_json::from_slice(line).unwrap_or_default();
        let main = event["agent"].is_null();
        match event["kind"].as_str() {
            Some("turn.end") if main => return Ok(false),
            Some("turn.start") if main => starts += 1,
            _ => {}
        }
    }
    Ok(starts <= 1)
}

/// Whether `prompt` holds the task of the launch `held`.
fn holds(prompt: &Prompt, held: &Value) -> bool {
    let length = held["length"].as_u64();
    let length = length.and_then(|length| usize::try_from(length).ok());
    let kept = held["digest"].as_str();
    length.is_some_and(|length| {
        let mut tasks = prompt.tasks(length);
        tasks.any(|task| kept == Some(&digest(task)))
    })
}

fn digest(task: &str) -> String {
    format!("{:x}", Sha256::digest(task.as_bytes()))
}

/// Whether the launch `held` was made by the call `call` of `launcher`'s session.
fn is_call(held: &Value, launcher: &Agent, call: Option<&str>) -> bool {
    let made = &held["launcher"];
    held["call"].as_str() == call
        && made["host"] == launcher.host.as_str()
        && made["session"] == launcher.session.as_str()
}

/// Whether `held` was kept no more than `seconds` before `now`; not where its time does not read.
fn is_within(held: &Value, seconds: u64, now: Time) -> bool {
    home_json::time(&held["at"])
        .is_some_and(|at| now.unix_seconds().saturating_sub(at.unix_seconds()) <= seconds)
}

fn with_time(mut link: Value, at: Time) -> Value {
    link["at"] = json!(at.to_string());
    link
}

/// The object `delegates.json` holds.
struct File(Map<String, Value>);

impl File {
    fn read(held: Option<&[u8]>) -> Self {
        Self(home_json::object(held))
    }

    fn launches(&mut self) -> &mut Vec<Value> {
        let held = self.0.entry("launches").or_insert_with(|| json!([]));
        if !held.is_array() {
            *held = json!([]);
        }
        held.as_array_mut().expect("made a list")
    }

    fn links(&mut self) -> &mut Map<String, Value> {
        let held = self.0.entry("links").or_insert_with(|| json!({}));
        if !held.is_object() {
            *held = json!({});
        }
        held.as_object_mut().expect("made an object")
    }
}

/// Changes what `delegates.json` holds, and writes it where `change` says that it did.
fn change(home: &Home, change: impl FnOnce(&mut File) -> bool) -> Result<(), Failure> {
    home.update(HomeFile::Delegates, |held| {
        let mut file = File::read(held.as_deref());
        change(&mut file).then(|| home_json::ordered(&file.0))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests;

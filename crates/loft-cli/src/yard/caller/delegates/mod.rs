//! The link of a T3 delegate to its launcher (the Feature "Link a T3 delegate to its launcher"),
//! kept in `~/.yard/delegates.json`. An agent's call of T3 Code's `delegate_task` is kept as a
//! launch, by the length and the digest of its task and none of its words. The session whose
//! first prompt holds that task is linked to the agent; one whose first prompt T3 Code says an
//! agent sent, with a task no launch holds, is linked to a launcher that is not known.

mod prompt;

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use yardlog::actor::identity::session_key;
use yardlog::{Agent, Delegate, Time};
use yardlog_store::home::{Home, HomeFile};

use super::Continuations;
use crate::yard::failure::Failure;
use crate::yard::home_json::{self, KEPT};
use prompt::Prompt;

/// The tool by which an agent has T3 Code launch another, whatever name its host gives the tool's
/// server.
const DELEGATE_TASK: &str = "delegate_task";

/// What stands before the tool's name where a host joins it to its server's by a single `-`: T3 Code
/// keeps the name `t3-code` for its own server.
const HYPHENATED: &str = "t3-code-";

/// How long a launch waits for its session, in seconds: 24 hours.
const WAITS: u64 = 24 * 60 * 60;

/// The longest that a host's call waits to keep a launch or a link while another process changes
/// what the machine keeps.
const PATIENCE: Duration = Duration::from_secs(1);

/// Whether the tool a host calls `name` is `delegate_task`, by the last part of the name, as in
/// `mcp__t3-code__delegate_task` and `MCP:delegate_task`. A single `_` or `-` before it is of a
/// longer name, as in `spawn_delegate_task`, and so is `__` where a `:` or a `/` ends the server's. A
/// single `-` does not show where the server's name ends, so only [`HYPHENATED`] is taken for one.
fn launches(name: &str) -> bool {
    let server = name.strip_suffix(DELEGATE_TASK);
    server.is_some_and(|server| {
        let ends = |end: char| !end.is_alphanumeric() && !matches!(end, '_' | '-');
        server.is_empty()
            || server == HYPHENATED
            || server.ends_with(ends)
            || (server.ends_with("__") && !server.contains([':', '/']))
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

    /// The launch, where its host may have cut text short, as `is_whole` says of each: none where
    /// the task is cut, since no child's prompt holds it so, and without a role that is.
    pub fn uncut(mut self, is_whole: impl Fn(&str) -> bool) -> Option<Self> {
        self.role = self.role.filter(|role| is_whole(role));
        is_whole(&self.task).then_some(self)
    }

    fn of(input: &Value) -> Option<Self> {
        if let Some(text) = input.as_str() {
            let read: Value = serde_json::from_str(text).ok()?;
            return read.is_object().then(|| Self::of(&read))?;
        }
        let task = input["task"].as_str().map(str::trim);
        match task.filter(|task| !task.is_empty()) {
            Some(task) => Some(Self {
                task: task.to_owned(),
                role: input["role"].as_str().and_then(Delegate::kept_role),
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
        // A host may tell of one call twice, even once its child is linked.
        if call.is_some()
            && file
                .links()
                .values()
                .any(|held| is_call(held, launcher, call))
        {
            return false;
        }
        let waiting = file.launches();
        waiting.retain(|held| !(call.is_some() && is_call(held, launcher, call)));
        waiting.retain(|held| home_json::is_within(&held["at"], WAITS, at));
        waiting.push(kept);
        true
    })
}

/// Forgets the launch that the call `call` of the tool `name` in `launcher`'s session made, since it
/// failed and launched nothing; a call of another tool made none.
pub fn forget(home: &Home, launcher: &Agent, (name, call): (&str, &str)) -> Result<(), Failure> {
    if !launches(name) {
        return Ok(());
    }
    change(home, |file| {
        let waiting = file.launches();
        let before = waiting.len();
        waiting.retain(|held| !is_call(held, launcher, Some(call)));
        waiting.len() != before
    })
}

/// What a session's first prompt may link its main agent to.
#[derive(Clone, Copy)]
pub enum Takes<'a> {
    /// The launcher of a launch, or one that is not known.
    Any,
    /// The launcher of a launch alone.
    Launch,
    /// The launcher of a launch alone, made in a real directory it says yes to.
    LaunchFrom(&'a dyn Fn(&Path) -> bool),
}

/// Links `agent`, the main agent of a session whose `prompt` starts at `at`, to the launcher of the
/// earliest launch it `takes` that holds the prompt's task, or where none does, to one that is not
/// known, where it takes any; whether it is linked by this prompt, which two hooks may hear.
///
/// A prompt no agent can have sent links nothing, and neither does one that is not the session's
/// first, as `prompted`, whether the adapter heard an earlier one, and the session's record say.
pub fn link(
    home: &Home,
    agent: &Agent,
    (prompt, at): (&str, Time),
    (takes, prompted): (Takes, impl FnOnce() -> bool),
) -> Result<bool, Failure> {
    let Some(prompt) = Prompt::read(prompt) else {
        return Ok(false);
    };
    if prompted() || !is_first(home, agent)? {
        return Ok(false);
    }
    // Kept by directory, since what says so asks git, and is asked again while the file is locked.
    let mut nearness: HashMap<String, bool> = HashMap::new();
    let mut is_near = |held: &Value| match takes {
        Takes::LaunchFrom(near) => held["dir"].as_str().is_some_and(|dir| {
            let known = nearness.entry(dir.to_owned());
            *known.or_insert_with(|| near(Path::new(dir)))
        }),
        Takes::Any | Takes::Launch => true,
    };
    let takes_any = matches!(takes, Takes::Any);
    let mut launched = |file: &mut File| {
        let mut launches = file.launches().iter();
        launches.position(|held| {
            home_json::is_within(&held["at"], WAITS, at)
                && Delegate::read(held).is_some()
                && holds(&prompt, held)
                && is_near(held)
        })
    };
    // Looked at first, since a change makes the directory it is kept in.
    let mut kept = File::read(home.read(HomeFile::Delegates)?.as_deref());
    let session = session_key(&agent.host, &agent.session);
    if kept.links().contains_key(&session) {
        return Ok(true);
    }
    if !takes_any && launched(&mut kept).is_none() {
        return Ok(false);
    }
    let mut linked = false;
    change(home, |file| {
        if file.links().contains_key(&session) {
            linked = true;
            return false;
        }
        let launch = launched(file).map(|found| file.launches().remove(found));
        let link = match launch {
            Some(mut launch) => {
                // The digest of the task serves no longer.
                if let Some(held) = launch.as_object_mut() {
                    held.retain(|name, _| !matches!(name.as_str(), "length" | "digest"));
                }
                launch
            }
            None => match prompt.unknown().filter(|_| takes_any) {
                Some(unknown) => unknown.json(),
                None => return false,
            },
        };
        linked = true;
        file.links()
            .retain(|_, held| home_json::is_within(&held["at"], KEPT, at));
        file.links().insert(session, with_time(link, at));
        true
    })?;
    Ok(linked)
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

/// Changes what `delegates.json` holds, and writes it where `change` says that it did. Fails where
/// another process keeps the machine's files locked past [`PATIENCE`], since a host's call waits.
fn change(home: &Home, change: impl FnOnce(&mut File) -> bool) -> Result<(), Failure> {
    let until = crate::yard::clock().elapsed() + PATIENCE;
    home_json::update(home, HomeFile::Delegates, Some(until), |held| {
        let mut file = File::read(held.as_deref());
        change(&mut file).then(|| home_json::ordered(&file.0))
    })
}

#[cfg(test)]
mod tests;

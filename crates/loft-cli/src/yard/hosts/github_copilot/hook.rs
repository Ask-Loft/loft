//! One native hook object of the Copilot runtime, checked whole before anything of Yard is read for
//! it: the object of a hook registered by its `PascalCase` name, which names its event in
//! `hook_event_name` and its session in `session_id`. A camelCase registration gives neither, so
//! its object is refused, and so is one that names its event or its session twice and differently.
//! Every refusal is in fixed words: what a hook held reaches no diagnostic.

use std::path::PathBuf;

use serde_json::Value;
use yardlog::actor::identity::is_session_id;

use crate::yard::hosts::native::{self, Fields, Result, UNPLACED};

/// The sources a session starts from, as the runtime gives them.
const SOURCES: [&str; 3] = ["new", "startup", "resume"];

/// The variable in which the runtime names the session's project to a hook.
const PROJECT: &str = "COPILOT_PROJECT_DIR";

/// The fields by which a hook names a subagent, as the runtime spells them for either registration. A
/// hook of the main agent holds none of them, so one that holds any, whatever its value, is not known
/// to be that agent's.
const OTHER_AGENTS: [&str; 8] = [
    "agent_id",
    "agentId",
    "agent_type",
    "agentType",
    "agent_name",
    "agentName",
    "parent_agent_id",
    "parentAgentId",
];

/// What a hook of an event the provider serves reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The session started or was resumed. The prompt that may have opened it asks for nothing: the
    /// runtime gives that prompt in a hook of its own.
    Start,
    /// The person's prompt.
    Prompt,
    /// The person's prompt by which a session in which Yard Client waits asks for it. Nothing else of
    /// a prompt is read.
    Asks,
}

pub struct Hook<'a> {
    pub event: Event,
    pub session: &'a str,
    /// Where the session works, by its real path.
    pub dir: String,
    /// Whether it is the session's main agent's beyond doubt.
    pub main: bool,
}

/// The hook `hook` holds: none where it reports an event the provider does not serve, of which
/// nothing more is asked.
pub fn read(hook: &Fields) -> Result<Option<Hook<'_>>> {
    let text = |field: &str| hook.get(field).and_then(Value::as_str);
    let name = named(
        hook,
        ["hook_event_name", "hookEventName"],
        "the hook names two events",
    )?;
    let name = name.filter(|name| native::is_event_name(name));
    let event = match name.ok_or("the hook names no valid event")? {
        "SessionStart" if text("source").is_some_and(|source| SOURCES.contains(&source)) => {
            Event::Start
        }
        "SessionStart" => return Err("the hook names no source of a session's start"),
        "UserPromptSubmit" => match text("prompt").ok_or("the hook gives no prompt")? {
            prompt if native::asks(prompt) => Event::Asks,
            _ => Event::Prompt,
        },
        _ => return Ok(None),
    };
    let session = named(
        hook,
        ["session_id", "sessionId"],
        "the hook names two sessions",
    )?;
    let session = session.filter(|session| is_session_id(session));
    let session = session.ok_or("the hook names no valid session")?;
    let main = !OTHER_AGENTS.iter().any(|field| hook.contains_key(*field));
    let dir = place(hook)?;
    Ok(Some(Hook {
        event,
        session,
        dir,
        main,
    }))
}

/// The text `hook` gives under `name`, refused as `two` where it gives another value under `alias`,
/// the name a camelCase registration would give it. What it gives under the alias alone is not taken.
fn named<'a>(
    hook: &'a Fields,
    [name, alias]: [&str; 2],
    two: &'static str,
) -> Result<Option<&'a str>> {
    native::one(hook, [name, alias], two)?;
    Ok(hook.get(name).and_then(Value::as_str))
}

/// The real directory `hook` names, which must lie in the project the runtime names, if any. The
/// project tells nothing more: it may itself be a folder within a repository.
fn place(hook: &Fields) -> Result<String> {
    let dir = hook.get("cwd").ok_or(UNPLACED).and_then(native::absolute)?;
    let dir = native::real(dir)?;
    if let Some(project) = std::env::var_os(PROJECT).map(PathBuf::from) {
        let holds = |root: PathBuf| dir.starts_with(root);
        if !(project.is_absolute() && native::real(&project).is_ok_and(holds)) {
            return Err("the hook's working directory lies in no project directory of its session");
        }
    }
    Ok(dir.display().to_string())
}

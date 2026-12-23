//! One native hook object of the Copilot runtime, checked before anything of Yard is read for it: the
//! object of a hook registered by its `PascalCase` name, which names its event in `hook_event_name` and
//! its session in `session_id`. A camelCase registration gives neither, so its object is refused, and so
//! is one that names its event or its session twice and differently. Every refusal is in fixed words:
//! what a hook held reaches no diagnostic.

use std::path::PathBuf;

use serde_json::Value;
use yardlog::Time;
use yardlog::actor::identity::is_session_id;

use super::call;
use crate::yard::hosts::native::fields::one;
use crate::yard::hosts::native::report::{Event, Moved, Report};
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

/// A hook of an event the provider serves, which is the session's main agent's beyond doubt.
pub struct Hook<'a> {
    pub report: Report<'a>,
    /// Whether it is the person's prompt that asks for Yard. The one a start gives, which the runtime
    /// tells of in a hook of its own, asks for nothing.
    pub asks: bool,
    /// The text of a prompt, of which only the lines T3 Code wrote and a digest are read, and
    /// nothing is kept.
    pub prompt: Option<&'a str>,
    pub session: &'a str,
    /// When the event happened, by the runtime's clock, where the hook gives a time.
    pub at: Option<&'a str>,
    /// Where the session works, by its real path.
    pub dir: String,
}

/// The hook `hook` holds: none where it reports an event the provider does not serve, of which nothing
/// more is asked, or is not known to be the main agent's.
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
            Event::SessionStart
        }
        "SessionStart" => return Err("the hook names no source of a session's start"),
        "UserPromptSubmit" => Event::Prompt,
        "Stop" => Event::Stop,
        "SessionEnd" => Event::SessionEnd,
        "PreToolUse" => Event::Tool(Moved::Begins),
        "PostToolUse" => Event::Tool(Moved::Ran),
        "PostToolUseFailure" => Event::Tool(Moved::Failed),
        _ => return Ok(None),
    };
    let prompts = event == Event::Prompt;
    let prompt = prompts.then(|| text("prompt").ok_or("the hook gives no prompt"));
    let prompt = prompt.transpose()?;
    let session = named(
        hook,
        ["session_id", "sessionId"],
        "the hook names two sessions",
    )?;
    let session = session.filter(|session| is_session_id(session));
    let session = session.ok_or("the hook names no valid session")?;
    let main = !OTHER_AGENTS.iter().any(|field| hook.contains_key(*field));
    // No such call is judged or recorded, and to refuse its hook would block it: where it is made and
    // what it holds are not asked.
    if !main && matches!(event, Event::Tool(_)) {
        return Ok(None);
    }
    let dir = place(hook)?;
    let at = text("timestamp").filter(|at| is_time(at));
    let call = match event {
        Event::Tool(moved) => Some(call::read(hook, &dir, moved)?),
        _ => None,
    };
    Ok(main.then_some(Hook {
        report: Report {
            event,
            turn: at.filter(|_| prompts),
            call,
            repairs: prompts,
        },
        asks: prompt.is_some_and(native::asks),
        prompt,
        session,
        at,
        dir,
    }))
}

/// Whether `at` is a time as the runtime gives a hook its own: UTC to the millisecond, such as
/// `2026-01-01T00:00:00.000Z`. The runtime names no turn, so the time of its prompt does: every hook of
/// the one prompt gives the same, and a text that is no time could be that of many.
fn is_time(at: &str) -> bool {
    second(at).is_some()
}

/// The second `at` falls in, where it [`is_time`].
pub fn second(at: &str) -> Option<Time> {
    let (second, millis) = at.strip_suffix('Z')?.split_once('.')?;
    let whole = millis.len() == 3 && millis.bytes().all(|byte| byte.is_ascii_digit());
    format!("{second}Z").parse().ok().filter(|_| whole)
}

/// The text `hook` gives under `name`, refused as `two` where it gives another value under `alias`,
/// the name a camelCase registration would give it. What it gives under the alias alone is not taken.
fn named<'a>(
    hook: &'a Fields,
    [name, alias]: [&str; 2],
    two: &'static str,
) -> Result<Option<&'a str>> {
    one(hook, [name, alias], two)?;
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

#[cfg(test)]
mod tests {
    use super::is_time;

    #[test]
    fn a_time_is_one_to_the_millisecond_as_the_runtime_writes_it() {
        assert!(is_time("2026-01-01T00:00:01.000Z"));
        for none in [
            "1",
            "2026-01-01",
            "2026-01-01T00:00:01Z",
            "2026-01-01T00:00:01.000",
            "2026-01-01T00:00:01.00Z",
            "2026-01-01T00:00:01.0000Z",
            "2026-01-01T00:00:01.+00Z",
            "2026-13-01T00:00:01.000Z",
            "2026-02-30T00:00:01.000Z",
            "2026-01-01T24:00:01.000Z",
        ] {
            assert!(!is_time(none), "{none}");
        }
    }
}

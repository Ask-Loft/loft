//! One native hook object of a Grok Build client, checked whole before anything of Yard is read
//! for it. The Terminal UI names its event in `hookEventName` and may repeat it, and its session,
//! under aliases; the Agents Window names its own in `hook_event_name` alone, so that the alias of
//! one client is never taken for the event of the other. A hook that says two things of its
//! client, its event, its session or its directory is refused. Every refusal is in fixed words:
//! what a hook held reaches no diagnostic.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use yardlog::actor::identity::is_session_id;

use super::{AGENTS_WINDOW, TERMINAL};
use crate::yard::hosts::translator::{Actor, Provider, Scene};

type Fields = Map<String, Value>;
type Result<T> = std::result::Result<T, &'static str>;

/// The most characters an event's name holds.
const NAME: usize = 64;

/// The fields by which a hook names another agent than its conversation's main one.
const OTHER_AGENTS: [&str; 4] = [
    "agent_id",
    "subagent_id",
    "parent_conversation_id",
    "parent_session_id",
];

/// A local client of Grok Build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    AgentsWindow,
    Terminal,
}

/// A session's start, by its client, with its main agent in its working directory.
pub struct Start {
    pub client: Client,
    pub scene: Scene,
}

impl Client {
    /// The client that sent `hook`, by the field that names its event, and that event: refused
    /// where the hook holds a field that only the other client sends.
    fn of(hook: &Fields) -> Result<(Self, &str)> {
        let client = if hook.contains_key("hookEventName") {
            Self::Terminal
        } else {
            Self::AgentsWindow
        };
        let (event, foreign): (_, &[&str]) = match client {
            Self::AgentsWindow => ("hook_event_name", &["sessionId", "workspaceRoot"]),
            Self::Terminal => (
                "hookEventName",
                &["conversation_id", "workspace_roots", "is_background_agent"],
            ),
        };
        let event = hook.get(event).and_then(Value::as_str);
        let event = event.filter(|event| is_event_name(event));
        let event = event.ok_or("the hook names no valid event")?;
        if foreign.iter().any(|field| hook.contains_key(*field)) {
            return Err("the hook holds the fields of both Grok Build clients");
        }
        if client == Self::Terminal
            && let Some(alias) = hook.get("hook_event_name")
            && !alias.as_str().is_some_and(|alias| repeats(alias, event))
        {
            return Err("the hook names two events");
        }
        Ok((client, event))
    }

    /// The event by which the client reports that a session starts.
    const fn session_start(self) -> &'static str {
        match self {
            Self::AgentsWindow => "sessionStart",
            Self::Terminal => "session_start",
        }
    }

    const fn provider(self) -> &'static Provider {
        match self {
            Self::AgentsWindow => &AGENTS_WINDOW,
            Self::Terminal => &TERMINAL,
        }
    }

    /// The session `hook` names: by either field of the Agents Window, by `sessionId` of the
    /// Terminal UI. Each field given must hold a session's id, and the same one.
    fn session(self, hook: &Fields) -> Result<&str> {
        let [first, second] = match self {
            Self::AgentsWindow => ["session_id", "conversation_id"],
            Self::Terminal => ["sessionId", "session_id"],
        };
        let id = |field: &str| -> Result<Option<&str>> {
            let Some(id) = hook.get(field) else {
                return Ok(None);
            };
            let id = id.as_str().filter(|id| is_session_id(id));
            id.map(Some).ok_or("the hook names no valid session")
        };
        match (id(first)?, id(second)?) {
            (Some(one), Some(other)) if one != other => Err("the hook names two sessions"),
            (Some(id), _) => Ok(id),
            (None, Some(id)) if self == Self::AgentsWindow => Ok(id),
            _ => Err("the hook names no valid session"),
        }
    }

    /// The directory the session works in: the Agents Window's only workspace root, and none
    /// where it has no root or several; the Terminal UI's `cwd`, which lies in its workspace. It
    /// is given by the real path that was checked, so that a link changed since leads nowhere else.
    fn directory(self, hook: &Fields) -> Result<Option<PathBuf>> {
        match self {
            Self::AgentsWindow => {
                let Some(roots) = hook.get("workspace_roots") else {
                    return Ok(None);
                };
                let roots = roots.as_array().ok_or(UNPLACED)?;
                let roots: Vec<&str> = roots.iter().map(absolute).collect::<Result<_>>()?;
                let [root] = roots[..] else {
                    return Ok(None);
                };
                real(root).map(Some)
            }
            Self::Terminal => {
                let named = |field: &str| hook.get(field).ok_or(UNPLACED).and_then(absolute);
                let (dir, root) = (real(named("cwd")?)?, real(named("workspaceRoot")?)?);
                if !dir.starts_with(root) {
                    return Err("the hook's working directory lies outside its workspace");
                }
                Ok(Some(dir))
            }
        }
    }

    /// Whether the session is beyond doubt the main agent's of a conversation a person has open.
    /// The Terminal UI's start gives its agent nothing, whoever it is.
    fn is_main(self, hook: &Fields) -> Result<bool> {
        if self == Self::Terminal {
            return Ok(true);
        }
        let background = match hook.get("is_background_agent") {
            Some(said) => said.as_bool().ok_or("the hook names no valid agent")?,
            // What the client leaves unsaid is not taken for a no.
            None => return Ok(false),
        };
        let another = OTHER_AGENTS.iter().any(|field| hook.contains_key(*field));
        Ok(!background && !another)
    }
}

/// Why a hook whose directory cannot be told is refused.
const UNPLACED: &str = "the hook names no absolute working directory that exists";

/// The session's start `hook` reports: none where it reports another event, or no session whose
/// main agent and directory are certain, which asks nothing of Yard.
pub fn start(hook: &Fields) -> Result<Option<Start>> {
    let (client, event) = Client::of(hook)?;
    if event != client.session_start() {
        return Ok(None);
    }
    let session = client.session(hook)?;
    let dir = client.directory(hook)?;
    let (Some(dir), true) = (dir, client.is_main(hook)?) else {
        return Ok(None);
    };
    let dir = dir.to_str().ok_or(UNPLACED)?;
    let scene = Scene::new(client.provider(), session, dir, Actor::Main)
        .map_err(|_| "the hook names no valid caller")?;
    Ok(Some(Start { client, scene }))
}

/// Whether `name` can name an event: a letter, then letters, digits, hyphens and underscores.
fn is_event_name(name: &str) -> bool {
    name.len() <= NAME
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// Whether `alias` names the Terminal UI's `event`: in the same words, or as it writes the alias,
/// `SessionStart` for `session_start`. Only an event of whole lowercase words has an alias of the
/// second form, so that no two events share one.
fn repeats(alias: &str, event: &str) -> bool {
    let capitalized = event.split('_').map(|word| {
        let (first, rest) = word.split_at_checked(1)?;
        let lowercase = |letter: u8| letter.is_ascii_lowercase() || letter.is_ascii_digit();
        let whole = first.as_bytes()[0].is_ascii_lowercase() && rest.bytes().all(lowercase);
        whole.then(|| first.to_ascii_uppercase() + rest)
    });
    alias == event || capitalized.collect::<Option<String>>().as_deref() == Some(alias)
}

fn absolute(path: &Value) -> Result<&str> {
    let path = path.as_str().filter(|path| Path::new(path).is_absolute());
    path.ok_or(UNPLACED)
}

/// The directory `path` by its real path, every link and `..` in it resolved.
fn real(path: &str) -> Result<PathBuf> {
    let real = Path::new(path).canonicalize().ok();
    real.filter(|real| real.is_dir()).ok_or(UNPLACED)
}

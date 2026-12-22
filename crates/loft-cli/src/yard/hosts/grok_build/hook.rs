//! One native hook object of a Grok Build client, checked whole before anything of Yard is read
//! for it. The Terminal UI names its event in `hookEventName` and may repeat it, and its session,
//! under aliases; the Agents Window names its own in `hook_event_name` alone, so that the alias of
//! one client is never taken for the event of the other. A hook that says two things of its
//! client, its event, its session, its directory or its tool call is refused. Every refusal is in
//! fixed words: what a hook held reaches no diagnostic.

use std::path::{Path, PathBuf};

use serde_json::Value;
use yardlog::actor::identity::is_session_id;

use super::call::{Call, Moved};
use super::fields::{Fields, Result, id};
use super::{AGENTS_WINDOW, TERMINAL};
use crate::yard::hosts::translator::{Provider, is_top};

/// The most characters an event's name holds.
const NAME: usize = 64;

/// The Terminal UI's name for the end of a turn the person interrupted.
const INTERRUPTED: &str = "stop_cancelled";

/// The Agents Window's `status` of a turn the person interrupted, of the three it gives: the others
/// are `completed` and `error`, which it gives for any it does not know.
const ABORTED: &str = "aborted";

/// The fields by which a hook names another agent than its session's main one. The Terminal UI
/// gives a subagent's session its type in each of its hooks, and the Agents Window gives a call a
/// subagent makes the call that runs the subagent.
const OTHER_AGENTS: [(&str, Tells); 12] = [
    ("agent_id", Tells::Agent),
    ("agent_type", Tells::Detail),
    ("subagent_id", Tells::Agent),
    ("subagent_type", Tells::Detail),
    ("subagentId", Tells::Agent),
    ("subagentType", Tells::Detail),
    ("parent_conversation_id", Tells::Parent),
    ("parent_session_id", Tells::Parent),
    ("parentSessionId", Tells::Parent),
    ("parent_tool_call_id", Tells::Detail),
    ("parentToolCallId", Tells::Detail),
    ("child_conversation_id", Tells::Child),
];

/// What a field of [`OTHER_AGENTS`] tells of the other agent.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tells {
    /// Its own id.
    Agent,
    /// The session it is part of.
    Parent,
    /// The session of its own.
    Child,
    /// Something else.
    Detail,
}

/// A local client of Grok Build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    AgentsWindow,
    Terminal,
}

/// What a hook reports, of the events the provider serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    SessionStart,
    SessionEnd,
    Prompt,
    /// The turn ended by itself, by an error too.
    Stop,
    /// The person interrupted the turn.
    Interrupted,
    /// A tool call began or ended.
    Tool(Moved),
}

/// Whom a hook's own fields name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// The main agent of a session a person has open.
    Main,
    /// A subagent, whose session's main agent may go on beside it.
    Another,
    /// A background agent, whose own the whole conversation is.
    Background,
    /// An agent the Agents Window names in fields that do not tell which, so that the conversation
    /// may be its own.
    Unclear,
    /// No one: the Agents Window says whether a conversation is a background agent's only as it
    /// starts and ends.
    NoOne,
}

/// Where a hook happened, by real paths, so that a link changed since leads nowhere else.
pub struct Place {
    /// The one root of the session's workspace.
    pub root: PathBuf,
    /// The directory the hook gives the session within it.
    pub dir: PathBuf,
}

impl Place {
    /// Whether the directory lies in a repository, or a worktree of one, within the root.
    pub fn in_another_repository(&self) -> bool {
        let mut below = self.dir.ancestors().take_while(|dir| *dir != self.root);
        below.any(is_top)
    }
}

/// A hook of an event the provider serves, by its client.
pub struct Hook<'a> {
    pub client: Client,
    pub event: Event,
    pub session: &'a str,
    pub named: Named,
    /// None where the Agents Window names no workspace root or several, or ends a conversation, whose
    /// workspace may be gone.
    pub place: Option<Place>,
    /// The turn's id, where the hook gives it.
    pub turn: Option<&'a str>,
    /// The tool call of a [`Event::Tool`].
    pub call: Option<Call<'a>>,
}

impl Hook<'_> {
    /// Whether the hook says where the session's main agent works from now on: a start or a
    /// prompt that names it.
    pub fn places_main_agent(&self) -> bool {
        let moves = matches!(self.event, Event::SessionStart | Event::Prompt);
        moves && self.named == Named::Main
    }

    /// Whether the hook ends a conversation of the Agents Window, whoever's it was: not where it
    /// names a subagent, whose end is not the conversation's.
    pub fn ends_conversation(&self) -> bool {
        let ends = self.client == Client::AgentsWindow && self.event == Event::SessionEnd;
        ends && self.named != Named::Another
    }
}

/// The hook `hook` holds: none where it reports an event the provider does not serve, of which
/// nothing more is asked.
pub fn read(hook: &Fields) -> Result<Option<Hook<'_>>> {
    let (client, name) = Client::of(hook)?;
    let event = match client.event(name) {
        Some(Event::Stop) if client.aborts(hook) => Event::Interrupted,
        Some(event) => event,
        None => return Ok(None),
    };
    let session = client.session(hook)?;
    let place = client.place(hook, event)?;
    let named = client.named(hook, session, event)?;
    let from = place.as_ref().map(|place| (&*place.root, &*place.dir));
    let call = match event {
        Event::Tool(moved) => Some(Call::read(hook, from, moved)?),
        _ => None,
    };
    let turn = match client {
        Client::AgentsWindow => "generation_id",
        Client::Terminal => "promptId",
    };
    Ok(Some(Hook {
        client,
        event,
        session,
        named,
        place,
        turn: hook.get(turn).and_then(id),
        call,
    }))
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

    /// The event the client calls `name`, where the provider serves it.
    fn event(self, name: &str) -> Option<Event> {
        Some(match (self, name) {
            (Self::AgentsWindow, "sessionStart") | (Self::Terminal, "session_start") => {
                Event::SessionStart
            }
            (Self::AgentsWindow, "sessionEnd") | (Self::Terminal, "session_end") => {
                Event::SessionEnd
            }
            (Self::AgentsWindow, "beforeSubmitPrompt") | (Self::Terminal, "user_prompt_submit") => {
                Event::Prompt
            }
            (Self::Terminal, INTERRUPTED) => Event::Interrupted,
            (_, "stop") | (Self::Terminal, "stop_failure") => Event::Stop,
            (Self::AgentsWindow, "preToolUse") | (Self::Terminal, "pre_tool_use") => {
                Event::Tool(Moved::Begins)
            }
            (Self::AgentsWindow, "postToolUse") | (Self::Terminal, "post_tool_use") => {
                Event::Tool(Moved::Ran)
            }
            (Self::AgentsWindow, "postToolUseFailure")
            | (Self::Terminal, "post_tool_use_failure") => Event::Tool(Moved::Failed),
            _ => return None,
        })
    }

    /// Whether `hook`, a stop, says that the person interrupted the turn.
    fn aborts(self, hook: &Fields) -> bool {
        let status = hook.get("status").and_then(Value::as_str);
        self == Self::AgentsWindow && status == Some(ABORTED)
    }

    pub const fn provider(self) -> &'static Provider {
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

    /// Where the session works: the Agents Window's only workspace root, and nowhere certain where
    /// it has no root or several; the Terminal UI's `cwd`, which lies in its workspace. A tool
    /// call's `cwd` is the directory the call runs in, which may lie outside the workspace or be
    /// gone by the call's end: the session is still where its workspace is.
    fn place(self, hook: &Fields, event: Event) -> Result<Option<Place>> {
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
                if event == Event::SessionEnd {
                    return Ok(None);
                }
                let root = real(root)?;
                let dir = root.clone();
                Ok(Some(Place { root, dir }))
            }
            Self::Terminal => {
                let named = |field: &str| hook.get(field).ok_or(UNPLACED).and_then(absolute);
                let (cwd, root) = (named("cwd")?, real(named("workspaceRoot")?)?);
                let dir = real(cwd).and_then(|dir| {
                    let within = dir.starts_with(&root);
                    within.then_some(dir).ok_or(OUTSIDE)
                });
                let dir = match event {
                    Event::Tool(_) => dir.unwrap_or_else(|_| root.clone()),
                    _ => dir?,
                };
                Ok(Some(Place { root, dir }))
            }
        }
    }

    /// Whom `hook` of `event` names. What the client leaves unsaid is not taken for a no.
    fn named(self, hook: &Fields, session: &str, event: Event) -> Result<Named> {
        let background = match hook.get("is_background_agent") {
            Some(said) => Some(said.as_bool().ok_or("the hook names no valid agent")?),
            None => None,
        };
        let another = OTHER_AGENTS
            .iter()
            .any(|(field, _)| hook.contains_key(*field));
        Ok(match (self, background) {
            (Self::Terminal, _) if another => Named::Another,
            _ if another => other(hook, session, event, background),
            (_, Some(true)) => Named::Background,
            (Self::AgentsWindow, Some(false)) if event == Event::SessionStart => Named::Main,
            (Self::AgentsWindow, _) => Named::NoOne,
            // Every hook of a subagent's session names the subagent.
            (Self::Terminal, _) => Named::Main,
        })
    }
}

/// Whom `hook` of the Agents Window's `session` names by a field of [`OTHER_AGENTS`]: a subagent of the
/// session, where each such field reads. A start could also be that of a conversation another agent
/// owns, so it must name the subagent, as one of this session and in no background agent's.
fn other(hook: &Fields, session: &str, event: Event, background: Option<bool>) -> Named {
    let given = OTHER_AGENTS.iter();
    let given = given.filter_map(|(field, tells)| Some((*tells, id(hook.get(*field)?))));
    let given: Vec<(Tells, Option<&str>)> = given.collect();
    if given.iter().any(|(_, value)| value.is_none()) {
        return Named::Unclear;
    }
    if event != Event::SessionStart {
        return Named::Another;
    }
    let told = |what: Tells| {
        let told = given.iter().filter(move |(tells, _)| *tells == what);
        told.map(|(_, value)| *value)
    };
    let own = Some(session);
    let mut agents = told(Tells::Agent);
    let named = agents
        .next()
        .is_some_and(|first| first != own && agents.all(|agent| agent == first));
    let part = told(Tells::Parent).all(|parent| parent == own)
        && told(Tells::Child).all(|child| child != own);
    if named && part && background != Some(true) {
        Named::Another
    } else {
        Named::Unclear
    }
}

/// Why a Terminal UI hook that happened outside its workspace is refused.
const OUTSIDE: &str = "the hook's working directory lies outside its workspace";

/// Why a hook whose directory cannot be told is refused.
const UNPLACED: &str = "the hook names no absolute working directory that exists";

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
    real.filter(|real| real.is_dir() && real.to_str().is_some())
        .ok_or(UNPLACED)
}

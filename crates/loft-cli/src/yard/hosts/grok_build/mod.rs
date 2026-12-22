//! Grok Build as a provider of the Yard translator, in both of its local clients. The Agents
//! Window gives a new conversation what its hook answers in `additional_context`; the Terminal UI
//! passes over what a session start's hook prints, so its agent reads Yard Log by itself, as the
//! session its shell names in `GROK_SESSION_ID`. Each client is a host of its own, so that one id
//! in both is two callers. A cloud agent's hooks are no part of this.
//!
//! A session's start joins the page server, which leaves a deliberate stop of it in effect: only
//! Claude Code's and Codex's starts lift one. Its turns and its tool calls are the main agent's
//! activity, and each call about to run is judged by the guards, whose refusal is answered in
//! the client's own words. Its active tasks return to open as its session ends or the person
//! interrupts its turn. A hook of an agent not known to be the main one records nothing and
//! is never held back. Neither client's stop is held open, and a breach only told of or recorded
//! is kept and not said.
//!
//! The commands of `loft yard` act for a conversation of the Agents Window from its start in the
//! foreground until it ends or starts again as another agent's.

mod call;
mod deadline;
mod fields;
mod hook;
mod session;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::{Map, Value, json};
use yardlog::Agent;

use super::translator::{self, Actor, Provider, Scene};
use crate::yard::failure::Failure;
use call::Moved;
use hook::{Client, Event, Hook, Named};
use session::{Session, State};

/// A client as a provider: its hooks tell of turns and tool calls, and of nothing else.
const fn provider(host: &'static str) -> Provider {
    Provider {
        host,
        events: &["turn.start", "turn.end", "tool.start", "tool.end"],
        usage: &[],
        native_questions: false,
        native_plans: false,
        task_mirroring: false,
    }
}

/// The host of the Agents Window's sessions.
pub const DESKTOP: &str = "grok-build";

static AGENTS_WINDOW: Provider = provider(DESKTOP);
static TERMINAL: Provider = provider("grok-build-tui");

/// The events the provider still holds of `agent`'s session, for a command's guards; none where
/// its host is neither client.
pub fn pending(agent: &Agent) -> (Vec<Value>, Vec<Value>) {
    let hosts = [AGENTS_WINDOW.host, TERMINAL.host];
    if hosts.contains(&agent.host.as_str()) {
        Session::of(&agent.host, &agent.session).held()
    } else {
        (Vec::new(), Vec::new())
    }
}

/// Why no command acts for a caller of the Agents Window. The words are the same for every id, and
/// give none back to try.
const UNRECORDED: &str = "the caller has no recorded start in the foreground, so Yard cannot act \
    for it. Do not run another Yard command or try another ID. Ask the person to check that \
    `sessionStart` ran in the client's Execution Log, then to start a new conversation in the \
    Agents Window";

/// Admits `session` of the Agents Window as a caller where a start placed its main agent and its
/// conversation is neither over nor another agent's now. The start tells the agent its id, so this
/// tells a mistaken id from the agent's own. It does not prove who runs the command.
pub fn admit(session: &str) -> Result<(), Failure> {
    let recorded = Session::of(DESKTOP, session).read().dir().is_some();
    // `home` is the schemas' word for what the Yard home could not give.
    let refused = || Failure::one("home", UNRECORDED);
    recorded.then_some(()).ok_or_else(refused)
}

/// The native reply to the hook object `native`: an empty object where the client has nothing to
/// do with one, or why the hook is refused.
pub fn answer(native: &Map<String, Value>, port: u16) -> Result<Value, &'static str> {
    let Some(hook) = hook::read(native)? else {
        return Ok(json!({}));
    };
    let session = Session::of(hook.client.provider().host, hook.session);
    let mut seen = session.read();
    let ends = hook.ends_conversation();
    // First, since the rest of an end may wait for Yard Log longer than the client does for the hook.
    let recorded = !ends || session.end();
    if ends && seen.dir().is_none() {
        // Told again, the end settles what the first left undone.
        seen.works_in(session.ended_in().as_deref());
    }
    let reply = settled(hook, &session, seen, port)?;
    let failed = "the hook cannot record that the conversation ended";
    recorded.then_some(reply).ok_or(failed)
}

/// The reply to `hook` of `session`, as it was `seen` before, once the hook is taken in.
fn settled(hook: Hook, session: &Session, seen: State, port: u16) -> Result<Value, &'static str> {
    let passed = passed(&hook);
    let Some(dir) = main_dir(&hook, &seen, session) else {
        // A conversation that starts again as another agent's is the main agent's no longer.
        if hook.event == Event::SessionStart {
            match hook.client {
                Client::AgentsWindow if !session.revoke() => {
                    return Err("the hook cannot record that the conversation is another agent's");
                }
                // A subagent names itself in each of its hooks, so that none is taken for the main
                // agent's by what the session keeps.
                Client::Terminal if seen.dir().is_some() => drop(session.displace()),
                _ => {}
            }
        }
        // What the main agent of a conversation that is over left is still delivered.
        if session.ended_in().is_some() {
            session.post(session::deadline());
        }
        return Ok(passed);
    };
    let scene = Scene::new(hook.client.provider(), hook.session, &dir, Actor::Main)
        .map_err(|_| "the hook names no valid caller")?;
    if !scene.uses_loft() {
        // The session works there from now on: a tool of it is no longer the tree's it was in.
        if hook.places_main_agent() {
            session.revoke();
        }
        return Ok(passed);
    }
    if hook.event == Event::SessionStart {
        return Ok(started(&hook, &scene, session, port));
    }
    let client = hook.client;
    let until = session::deadline();
    let taken = session.record(hook, &scene, seen, until);
    // No hook may follow the one that ends the work, so its events go first: the release waits for
    // as long as another write holds Yard Log.
    session.post(until);
    if taken.as_ref().is_ok_and(|taken| taken.ended) {
        session::release(&scene.caller(), scene.dir(), port);
    }
    let refused = taken.map_err(|_| "the clock cannot be read")?.refused;
    Ok(refused.map_or(passed, |words| refusal(client, &words)))
}

/// The directory the session's main agent works in, where `hook` is that agent's beyond doubt.
/// The Agents Window's is by what the conversation's start said, of the same workspace; the
/// Terminal UI's is where its start or last prompt was given, wherever a tool of it runs. Where
/// neither was heard, a tool tells of no tree: its workspace may use Loft around a repository
/// where the session started, which does not. Where what was heard cannot be read, a refusal is
/// not to fall with it: the tool is then judged by its workspace where the session wrote Yard Log
/// in that worktree, which is known apart from its state, unless it runs in another repository
/// within it.
fn main_dir(hook: &Hook, seen: &State, session: &Session) -> Option<String> {
    let place = hook.place.as_ref()?;
    let calls = matches!(hook.event, Event::Tool(_));
    let known = seen.dir();
    let dir = place.dir.to_str()?;
    match hook.named {
        Named::Another | Named::Background => None,
        // A start says whose the conversation is, or leaves it open.
        Named::NoOne if hook.event == Event::SessionStart => None,
        Named::NoOne => known.filter(|known| *known == dir),
        Named::Main if calls && known.is_none() && session.is_lost() => {
            let root = place.root.to_str()?;
            let scene = Scene::new(hook.client.provider(), hook.session, root, Actor::Main);
            let own = scene.is_ok_and(|scene| scene.wrote_yard_log());
            (own && !place.in_another_repository()).then_some(root)
        }
        Named::Main if calls => known.filter(|known| Path::new(known).starts_with(&place.root)),
        Named::Main => Some(dir),
    }
    .map(str::to_owned)
}

/// The reply that lets go on what `hook` came before. The Agents Window takes an answer without a
/// permission for a malformed one, and blocks the call.
fn passed(hook: &Hook) -> Value {
    match (hook.client, hook.event) {
        (Client::AgentsWindow, Event::Tool(Moved::Begins)) => json!({"permission": "allow"}),
        (Client::AgentsWindow, Event::Prompt) => json!({"continue": true}),
        _ => json!({}),
    }
}

/// The reply that denies the call a guard refuses in `words`: the Agents Window shows the one
/// message to the person or its agent by where the call was denied, so both say the same.
fn refusal(client: Client, words: &str) -> Value {
    match client {
        Client::AgentsWindow => {
            json!({"permission": "deny", "user_message": words, "agent_message": words})
        }
        Client::Terminal => json!({"decision": "deny", "reason": words}),
    }
}

/// Joins the page server for the main agent that starts in `scene`, posts what an earlier run of
/// the session left, and gives the client's reply: what the Agents Window's agent is told.
fn started(hook: &Hook, scene: &Scene, session: &Session, port: u16) -> Value {
    let agent = scene.caller();
    let guarded = session.place(scene.dir());
    session::join(&agent, scene.dir(), port);
    session.post(session::deadline());
    match hook.client {
        Client::AgentsWindow => {
            json!({ "additional_context": context(&agent, scene, guarded, port) })
        }
        Client::Terminal => json!({}),
    }
}

/// What the Agents Window's agent is told in place of a briefing that cannot be had. Why it cannot
/// is left out: an error may quote Yard Log or name a path.
const UNAVAILABLE: &str = "Yard is unavailable.";

/// What the Agents Window's agent is told where nothing could be kept of where it works: only its
/// conversation's start says that it is the main agent, so its later hooks are no one's, and no
/// command knows its caller unless an earlier start was kept.
const UNGUARDED: &str = "Yard's guards are unavailable in this conversation, and `loft yard` can \
    refuse its caller.";

/// The briefing of `agent`, which starts in `scene`, with a notice where its hooks will not be
/// `guarded`, followed by the arguments that name it to
/// `loft yard`, the session joined to its option, since an id may begin with a dash as an option
/// does. An agent whose briefing cannot be had is given its arguments all the same, since nothing
/// else tells it who it is.
fn context(agent: &Agent, scene: &Scene, guarded: bool, port: u16) -> String {
    let briefing = translator::briefing(agent, scene.dir(), port);
    let mut text = briefing.unwrap_or_else(|_| UNAVAILABLE.to_owned());
    if !guarded {
        text = format!("{text}\n{UNGUARDED}");
    }
    format!(
        "{text}\nYard caller: --host {} --session={}. Use these arguments for Yard commands.",
        agent.host, agent.session
    )
}

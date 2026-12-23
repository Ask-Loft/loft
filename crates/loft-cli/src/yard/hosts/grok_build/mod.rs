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
//! Where Yard Client waits to be asked, a session's start keeps only where its main agent works, by
//! which the Agents Window's caller is known, and nothing else is recorded or judged until the
//! person's prompt asks ([`hook::ASKED_BY`]), the session writes Yard Log or its branch holds an
//! Assembly under way. A prompt that asks is recorded for its session alone, and makes no caller.
//!
//! The commands of `loft yard` act for a conversation of the Agents Window from its start in the
//! foreground until it ends or starts again as another agent's.

mod admission;
mod call;
mod deadline;
mod event;
mod fields;
mod hook;
mod place;
mod session;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde_json::{Map, Value, json};
use yardlog::Agent;

use super::translator::{self, Actor, Acts, Provider, Scene};
pub use admission::{admit, admit_continued};
use call::Moved;
use event::Event;
use hook::{Client, Hook, Named};
use place::Where;
use session::{Session, State};

/// A client as a provider: its hooks tell of turns and tool calls, and of nothing else.
const fn provider(host: &'static str, session_variable: Option<&'static str>) -> Provider {
    Provider {
        host,
        session_variable,
        events: &["turn.start", "turn.end", "tool.start", "tool.end"],
        usage: &[],
        native_questions: false,
        native_plans: false,
        task_mirroring: false,
    }
}

/// The host of the Agents Window's sessions.
pub const DESKTOP: &str = "grok-build";

static AGENTS_WINDOW: Provider = provider(DESKTOP, None);
static TERMINAL: Provider = provider("grok-build-tui", Some("GROK_SESSION_ID"));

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
    let recorded = match hook.named {
        _ if !ends => true,
        Named::Background | Named::Unclear => session.revoke(),
        _ => session.end(),
    };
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
    let asked = asks(&hook);
    let Some(dir) = main_dir(&hook, &seen, session) else {
        // A conversation that starts again as another agent's is the main agent's no longer, and
        // a subagent's start in it leaves it the main agent's. Each other start of the Terminal UI
        // is the main agent's, and a subagent names itself in each of its hooks there, so that none
        // is taken for the main agent's by what the session keeps.
        let taken_over = hook.event == Event::SessionStart && hook.named != Named::Another;
        if taken_over && !session.revoke() {
            return Err("the hook cannot record that the conversation is another agent's");
        }
        // What the main agent of a conversation that is over left is still delivered.
        if session.ended_in().is_some() {
            session.post(session::deadline());
        }
        return Ok(passed);
    };
    let scene = Scene::new(hook.client.provider(), hook.session, &dir, Actor::Main)
        .map_err(|_| "the hook names no valid caller")?;
    // A directory that is gone as its turn or session ends tells nothing of what Yard Client does
    // there: it does as it did when the session was last heard.
    let gone = hook.ends() && !Path::new(&dir).is_dir();
    // A prompt an agent sent through T3 Code links the session to its launcher.
    let heard = (!gone).then(|| scene.heard(hook.prompt, || seen.prompted()));
    let (acts, linked) = heard.unzip();
    match acts {
        None if seen.waits() && !scene.chose() => return Ok(passed),
        None | Some(Acts::On(_)) => {}
        Some(Acts::Off) => {
            // The session works there from now on: a tool of it is no longer the tree's it was in.
            if hook.places_main_agent() {
                session.revoke();
            }
            return Ok(passed);
        }
        Some(Acts::Waits(_)) if hook.places_main_agent() => {
            let known = session.place(scene.dir(), true);
            let tells = (hook.client, hook.event) == (Client::AgentsWindow, Event::SessionStart);
            return Ok(if tells {
                json!({ "additional_context": waiting(&scene.caller(), known) })
            } else {
                passed
            });
        }
        Some(Acts::Waits(_)) => return Ok(passed),
    }
    if hook.event == Event::SessionStart {
        return Ok(started(&hook, &scene, session, port));
    }
    if asked || linked == Some(true) {
        // Its start, where Yard Client still waited, joined no page server.
        session::join(&scene.caller(), scene.dir(), port);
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

/// Records that the session of `hook` asks for Yard, where it is a prompt by which one in which Yard
/// Client waits does; whether it did. The Agents Window does not say in a prompt that it is the
/// main agent's, so what is recorded makes no caller: that takes a start in the foreground.
fn asks(hook: &Hook) -> bool {
    if !hook.asks || !matches!(hook.named, Named::Main | Named::NoOne) {
        return false;
    }
    let ask = || {
        let dir = hook.place.at()?.dir.to_str()?;
        let scene = Scene::new(hook.client.provider(), hook.session, dir, Actor::Main).ok()?;
        matches!(scene.acts(), Acts::Waits(_)).then(|| scene.ask().is_ok())
    };
    ask() == Some(true)
}

/// The directory the session's main agent works in, where `hook` is that agent's beyond doubt.
/// The end of a conversation is its main agent's where the conversation is, and settles the work
/// where its start was recorded, whatever has become of the workspace since; and so is the end of a
/// turn or a session that the Terminal UI tells of once its workspace or directory is gone. So is the
/// end of a turn that the Agents Window tells of then, where the root that is gone is the very one the
/// conversation's start recorded.
///
/// Any other hook of the Agents Window is by what the conversation's start said, of the same workspace; the
/// Terminal UI's is where its start or last prompt was given, wherever a tool of it runs. Where
/// neither was heard, a tool tells of no tree: its workspace may use Loft around a repository
/// where the session started, which does not. Where what was heard cannot be read, a refusal is
/// not to fall with it: the tool is then judged by its workspace where the session wrote Yard Log
/// in that worktree, which is known apart from its state, unless it runs in another repository
/// within it.
fn main_dir(hook: &Hook, seen: &State, session: &Session) -> Option<String> {
    let ends = hook.ends_conversation() && hook.named == Named::NoOne;
    let gone = match (&hook.place, hook.named) {
        (Where::Gone(_), Named::Main) => true,
        (Where::Gone(lay), Named::NoOne) => seen.dir().is_some_and(|known| Path::new(known) == lay),
        _ => false,
    };
    if ends || gone {
        return seen.dir().map(str::to_owned);
    }
    let place = hook.place.at()?;
    let calls = matches!(hook.event, Event::Tool(_));
    let known = seen.dir();
    let dir = place.dir.to_str()?;
    match hook.named {
        Named::Another | Named::Background | Named::Unclear => None,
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
    let guarded = session.place(scene.dir(), false);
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

/// How the person asks for Yard where Yard Client waits, as the agent is told it.
const ASKING: &str = "Once such a prompt comes, load the `yard` skill and read Yard Log as the \
    caller below.";

/// What the Agents Window's agent `agent` is told as it starts while Yard Client waits to be asked:
/// that it does, how the person asks and its caller, whose start is `known` or not.
fn waiting(agent: &Agent, known: bool) -> String {
    let asked_by = format!("a prompt whose first line is exactly `{}`", hook::ASKED_BY);
    let text = format!("{}\n{ASKING}", translator::waiting(&asked_by));
    named(agent, text, known)
}

/// The briefing of `agent`, which starts in `scene`, with a notice where its hooks will not be
/// `guarded`, followed by the arguments that name it to `loft yard`. An agent whose briefing cannot
/// be had is given its arguments all the same, since nothing else tells it who it is.
fn context(agent: &Agent, scene: &Scene, guarded: bool, port: u16) -> String {
    let briefing = translator::briefing(agent, scene.dir(), port);
    let text = briefing.unwrap_or_else(|_| UNAVAILABLE.to_owned());
    named(agent, text, guarded)
}

/// `text` followed by the arguments that name `agent` to `loft yard`, the session joined to its
/// option, since an id may begin with a dash as an option does, after a notice where its hooks
/// will not be `guarded`.
fn named(agent: &Agent, mut text: String, guarded: bool) -> String {
    if !guarded {
        text = format!("{text}\n{UNGUARDED}");
    }
    format!(
        "{text}\nYard caller: --host {} --session={}. Use these arguments for Yard commands.",
        agent.host, agent.session
    )
}

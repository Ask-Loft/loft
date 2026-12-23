//! GitHub Copilot as a provider of the Yard translator: the Copilot CLI and the Copilot target of a
//! local VS Code workspace, which run one runtime. Its hooks give no sign of which client runs them,
//! and a session keeps its id in either, so both are one host.
//!
//! A session's start is answered with its agent's briefing in `additionalContext`, the one field the
//! runtime takes for context: it passes over Grok Build's `additional_context`. Where Yard Client
//! waits to be asked, the start says only that. A prompt that asks is answered with the briefing
//! where the agent has yet to read the branch's Yard Log, since the runtime may run that prompt's hook
//! before the start's or without it, and a briefing may fail. So is the prompt by which T3 Code's
//! launch of the session has it served from then on. Every other prompt is answered with nothing.
//!
//! The guards judge each tool call about to run, whether or not a start was heard: a hook names its
//! session and where that works by itself. A refusal is answered in `permissionDecision`, and every
//! other judgment with nothing, which leaves the runtime's own checks of the call in force. Its turns
//! and tool calls are the main agent's activity. The runtime runs no hook for a turn the person
//! interrupts, so the next prompt or the session's end closes it, and only the session's end returns
//! its tasks to open. A stop is never held. No hook tells of a model request: where the runtime keeps
//! their counts by itself ([`usage`]), each hook tells of those the turn made before it.
//!
//! The runtime names the session to the shell of its agent, so a command run there acts for that
//! session's caller alone ([`admit`]).

mod call;
mod hook;
mod state;
mod turns;
mod usage;

use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::actor::identity::is_session_id;

use super::native::report::Event;
use super::native::session::{Session, deadline};
use super::native::{self, Fields, Keeps as _, Result};
use super::translator::{self, Actor, Acts, CallIds, Provider, Scene};
use crate::yard::failure::Failure;
use state::State;

/// The host of the sessions of both clients.
pub const HOST: &str = "github-copilot";

/// The variable in which the runtime names the session to the shell of its agent.
const SHELL_SESSION: &str = "COPILOT_AGENT_SESSION_ID";

/// The runtime as a provider. It names a call by one id through its turn: a hook that is registered
/// in two places tells of each call twice, and the two may run at once.
static COPILOT: Provider = Provider {
    call_ids: CallIds::OneCall,
    ..native::provider(HOST, "GitHub Copilot", Some(SHELL_SESSION))
};

/// Why no command acts for a caller. The words are the same for every id, and give none back to try.
const ANOTHER: &str = "the caller is not the session of this Copilot shell, so Yard cannot act for \
    it. Do not try another ID. Use the `Yard caller` arguments this session's own Yard context gave";

/// Admits `session` as a caller unless the command runs in the shell of another session's agent, or
/// of one that the runtime does not name plainly. Outside such a shell a caller is taken as it is
/// named. This tells a mistaken id from the agent's own and does not prove who runs the command.
pub fn admit(session: &str) -> std::result::Result<(), Failure> {
    let own = std::env::var_os(SHELL_SESSION);
    let is_own = own.is_none_or(|own| own == session && is_session_id(session));
    // `home` is the schemas' word for a caller that a host does not know.
    is_own
        .then_some(())
        .ok_or_else(|| Failure::one("home", ANOTHER))
}

/// The events the provider still holds of `agent`'s session, for a command's guards.
pub fn pending(agent: &Agent) -> (Vec<Value>, Vec<Value>) {
    session(&agent.session).held()
}

fn session(session: &str) -> Session<State> {
    Session::exact(HOST, session)
}

/// The native reply to the hook object `native`: an empty object where the runtime has nothing to do
/// with one, or why the hook is refused. A hook of an agent not known to be the main one is answered
/// with nothing.
pub fn answer(native: &Fields, port: u16) -> Result<Value> {
    let Some(hook) = hook::read(native)? else {
        return Ok(json!({}));
    };
    let session = session(hook.session);
    let scene = Scene::new(&COPILOT, hook.session, &hook.dir, Actor::Main)
        .map_err(|_| "the hook names no valid caller")?;
    let Ok(asked) = hook.asks.then(|| scene.ask_for_briefing()).transpose() else {
        // The session waits on, and its person asked.
        return Ok(context(native::UNAVAILABLE));
    };
    let starts = hook.report.event == Event::SessionStart;
    let prompts = hook.report.event == Event::Prompt;
    // A prompt an agent sent through T3 Code links the session to its launcher.
    let (acts, linked) = scene.heard(hook.prompt, || session.read().kept().prompted());
    match acts {
        Acts::On(_) => {}
        Acts::Waits(_) if starts => return Ok(context(&native::waiting())),
        _ => {
            if prompts && session.read().is_known() {
                let leaves = |state: &mut State| state.prompted(hook.at, false);
                session.update(false, deadline(), leaves);
            }
            return Ok(json!({}));
        }
    }
    if starts {
        let briefing = briefed(&scene, port);
        session.post(deadline());
        return Ok(briefing);
    }
    let briefing = (asked == Some(true) || linked).then(|| briefed(&scene, port));
    let until = deadline();
    let seen = session.read();
    // The runtime's database is read under no lock of the session's. What another hook takes in
    // meanwhile is left out as the rows are kept, and what is not kept is there for the next hook.
    let wanted = seen.wants().zip(hook.at);
    let made = wanted.map(|(wanted, at)| (usage::read(hook.session, &wanted, at), wanted));
    let event = hook.report.event;
    let first = |state: &mut State| {
        if let Some((found, wanted)) = made {
            state.take(&scene, &wanted, found);
        }
        state.moved(event, hook.at);
    };
    let taken = session.record(hook.report, &scene, seen, first, until);
    let refused = session.finish(taken, &scene, until, port)?;
    let refused = refused
        .map(|words| json!({ "permissionDecision": "deny", "permissionDecisionReason": words }));
    Ok(refused.or(briefing).unwrap_or_else(|| json!({})))
}

/// The reply that gives the main agent of `scene` its briefing, once its session joined the page
/// server.
fn briefed(scene: &Scene, port: u16) -> Value {
    let agent = scene.caller();
    native::join(&agent, scene.dir(), port);
    let briefing = translator::briefing(&agent, scene.dir(), port);
    context(&briefing.map_or_else(
        |_| native::UNAVAILABLE.to_owned(),
        |text| native::with_caller(&text, &agent),
    ))
}

/// The reply that gives the agent `text` as context.
fn context(text: &str) -> Value {
    json!({ "additionalContext": text })
}

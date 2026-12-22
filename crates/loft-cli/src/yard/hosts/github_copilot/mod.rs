//! GitHub Copilot as a provider of the Yard translator: the Copilot CLI and the Copilot target of a
//! local VS Code workspace, which run one runtime. Its hooks give no sign of which client runs them,
//! and a session keeps its id in either, so both are one host.
//!
//! A session's start is answered with its agent's briefing in `additionalContext`, the one field the
//! runtime takes for context: it passes over Grok Build's `additional_context`. Where Yard Client
//! waits to be asked, the start says only that. A prompt that asks is answered with the briefing
//! where the agent has yet to read the branch's Yard Log, since the runtime may run that prompt's hook
//! before the start's or without it, and a briefing may fail. Every other prompt is answered with
//! nothing.
//!
//! The runtime names the session to the shell of its agent, so a command run there acts for that
//! session's caller alone ([`admit`]).

mod hook;

use serde_json::{Value, json};
use yardlog::actor::identity::is_session_id;

use super::native::{self, Fields, Result};
use super::translator::{self, Actor, Acts, Provider, Scene};
use crate::yard::failure::Failure;
use hook::Event;

/// The host of the sessions of both clients.
pub const HOST: &str = "github-copilot";

/// The variable in which the runtime names the session to the shell of its agent.
const SHELL_SESSION: &str = "COPILOT_AGENT_SESSION_ID";

/// The runtime as a provider: its hooks give its agent context, and tell Yard of no activity.
static COPILOT: Provider = Provider {
    host: HOST,
    session_variable: Some(SHELL_SESSION),
    events: &[],
    usage: &[],
    native_questions: false,
    native_plans: false,
    task_mirroring: false,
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

/// The native reply to the hook object `native`: an empty object where the runtime has nothing to do
/// with one, or why the hook is refused. A prompt that does not ask, and a hook of an agent not known
/// to be the main one, are answered with nothing once they are checked.
pub fn answer(native: &Fields, port: u16) -> Result<Value> {
    let Some(hook) = hook::read(native)?.filter(|hook| hook.main) else {
        return Ok(json!({}));
    };
    let scene = Scene::new(&COPILOT, hook.session, &hook.dir, Actor::Main)
        .map_err(|_| "the hook names no valid caller")?;
    Ok(match hook.event {
        Event::Start => match scene.acts() {
            Acts::On(_) => briefed(&scene, port),
            Acts::Waits(_) => context(&native::waiting()),
            Acts::Off => json!({}),
        },
        Event::Asks => match scene.ask_for_briefing() {
            Ok(true) => briefed(&scene, port),
            Ok(false) => json!({}),
            // The session waits on, and its person asked.
            Err(_) => context(native::UNAVAILABLE),
        },
        Event::Prompt => json!({}),
    })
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

//! Grok Build as a provider of the Yard translator, in both of its local clients. The Agents
//! Window gives a new conversation what its hook answers in `additional_context`; the Terminal UI
//! passes over what a session start's hook prints, so its agent reads Yard Log by itself, as the
//! session its shell names in `GROK_SESSION_ID`. Each client is a host of its own, so that one id
//! in both is two callers. A cloud agent's hooks are no part of this.
//!
//! Only a session start is served. It records no activity and posts no event, and it leaves a
//! deliberate stop of the page server in effect, which only Claude Code's and Codex's starts lift.

mod hook;
#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};
use yardlog::Agent;

use super::translator::{self, Provider, Scene};
use hook::Client;

/// A client as a provider whose hooks make no event yet.
const fn provider(host: &'static str) -> Provider {
    Provider {
        host,
        events: &[],
        usage: &[],
        native_questions: false,
        native_plans: false,
        task_mirroring: false,
    }
}

static AGENTS_WINDOW: Provider = provider("grok-build");
static TERMINAL: Provider = provider("grok-build-tui");

/// The native reply to the hook object `native`: an empty object where the client has nothing to
/// do with one, or why the hook is refused.
pub fn answer(native: &Map<String, Value>, port: u16) -> Result<Value, &'static str> {
    let Some(start) = hook::start(native)? else {
        return Ok(json!({}));
    };
    let context = match start.client {
        Client::AgentsWindow => context(&start.scene, port),
        Client::Terminal => None,
    };
    Ok(context.map_or_else(|| json!({}), |text| json!({ "additional_context": text })))
}

/// What the Agents Window's agent is told in place of a briefing that cannot be had. Why it cannot
/// is left out: an error may quote Yard Log or name a path.
const UNAVAILABLE: &str = "Yard is unavailable.";

/// The main agent's briefing in `scene`, followed by the arguments that name it to `loft yard`, the
/// session joined to its option, since an id may begin with a dash as an option does: none where
/// its working tree does not use Loft. An agent whose briefing cannot be had is given its
/// arguments all the same, since nothing else tells it who it is.
fn context(scene: &Scene, port: u16) -> Option<String> {
    if !scene.uses_loft() {
        return None;
    }
    let agent = Agent::main_in(scene.provider.host, scene.session());
    let briefing = translator::briefing(&agent, scene.dir(), port);
    let text = briefing.unwrap_or_else(|_| UNAVAILABLE.to_owned());
    Some(format!(
        "{text}\nYard caller: --host {} --session={}. Use these arguments for Yard commands.",
        agent.host, agent.session
    ))
}

//! Each agent host's adapter, Claude Code's, Codex's and Grok Build's; the hook command that takes
//! its provider by name; the translator of what a host's hook reports; the answers to a guard's
//! breach their hooks share; the queue of the events an adapter has yet to post; and the upgrade
//! of what earlier adapters wrote.

pub mod claude;
pub mod codex;
pub mod doctor;
mod grok_build;
mod hook_replies;
mod outbox;
pub mod provider_hook;
mod translator;
pub mod upgrade;

use yardlog::actor::act::CLAUDE_CODE;

use crate::yard::session::codex_files;

/// The events the adapter of `agent`'s host still holds of its session, for a command's guards:
/// the Codex adapter and Grok Build's provider keep those they have yet to post, and Claude
/// Code's command hooks the edits under `spec/` that its mod posts in the background.
pub fn pending(agent: &yardlog::Agent) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    match agent.host.as_str() {
        codex_files::HOST => codex_files::held_of(&agent.session),
        CLAUDE_CODE => (Vec::new(), claude::pending(agent)),
        _ => grok_build::pending(agent),
    }
}

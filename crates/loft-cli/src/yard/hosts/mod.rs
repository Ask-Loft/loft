//! Each agent host's adapter, Claude Code's and Codex's, the translator of what a host's hook
//! reports, the answers to a guard's breach their hooks share, and the upgrade of what earlier
//! adapters wrote.

pub mod claude;
pub mod codex;
pub mod doctor;
mod hook_replies;
mod translator;
pub mod upgrade;

use crate::yard::session::codex_files;

/// The events the adapter of `agent`'s host still holds of its session, for a command's guards:
/// the Codex adapter keeps those it has yet to post, and Claude Code's mod posts each at once.
pub fn pending(agent: &yardlog::Agent) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    match agent.host.as_str() {
        codex_files::HOST => codex_files::held_of(&agent.session),
        _ => (Vec::new(), Vec::new()),
    }
}

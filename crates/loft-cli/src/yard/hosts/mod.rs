//! Each agent host's adapter, Claude Code's, Codex's, Grok Build's and GitHub Copilot's; the hook
//! command that takes its provider by name, and what its providers read alike; the translator of what
//! a host's hook reports; the answers their hooks share; the queue of the events an adapter has yet to
//! post, and what the page server's receipt says of a post; and the upgrade of what earlier adapters
//! wrote.

pub mod claude;
pub mod codex;
pub mod doctor;
mod github_copilot;
mod grok_build;
mod hook_replies;
mod native;
mod outbox;
pub mod provider_hook;
mod receipt;
mod translator;
pub mod upgrade;

use yardlog::actor::act::CLAUDE_CODE;
use yardlog::actor::identity::is_session_id;

use super::failure::Failure;

/// Whether a command of `loft yard` acts for `session` of `host`, or why it is refused: a session of
/// the Agents Window and one of GitHub Copilot each by its host's own rule, and one of any other host
/// as it is named.
pub fn admit(host: &str, session: &str) -> Result<(), Failure> {
    match host {
        grok_build::DESKTOP => grok_build::admit(session),
        github_copilot::HOST => github_copilot::admit(session),
        _ => Ok(()),
    }
}

/// Whether a session of `host` may be recorded as continuing `session`, or why it is refused: one of
/// the Agents Window where its end is known, and one of any other host as it is named.
pub fn admit_continued(host: &str, session: &str) -> Result<(), Failure> {
    match host {
        grok_build::DESKTOP => grok_build::admit_continued(session),
        _ => Ok(()),
    }
}

/// The events the adapter of `agent`'s host still holds of its session, for a command's guards:
/// the Codex adapter and the providers of `loft yard hook` keep those they have yet to post, and Claude
/// Code's command hooks the edits under `spec/` that its mod posts in the background. A command
/// takes any session id, and an adapter keeps each session in files its id names: one that no
/// hook would take names none, and leads to no other session's.
pub fn pending(agent: &yardlog::Agent) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    if !is_session_id(&agent.session) {
        return (Vec::new(), Vec::new());
    }
    match agent.host.as_str() {
        codex::HOST => codex::pending(agent),
        CLAUDE_CODE => claude::pending(agent),
        github_copilot::HOST => github_copilot::pending(agent),
        _ => grok_build::pending(agent),
    }
}

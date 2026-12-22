//! What a hook of either Grok Build client reports, of the events the provider serves.

use super::call::Moved;

/// An event the provider serves.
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

impl Event {
    /// Whether a turn or the session ends.
    pub const fn ends(self) -> bool {
        matches!(self, Self::Stop | Self::Interrupted | Self::SessionEnd)
    }
}

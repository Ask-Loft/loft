//! The Claude Code adapter: its hook, the events it records, its guards and the specification's
//! state.

pub(crate) mod events;
mod guard_after;
mod guard_commits;
pub(crate) mod guards;
pub(crate) mod hook;
mod spec_state;

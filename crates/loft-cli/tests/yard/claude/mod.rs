//! The Claude Code adapter: its hook, the events it records, its guards, the specification's
//! state, the Loft mod's observations it relays, what it keeps of a session's sight of Yard's
//! tools and what it carries on from an earlier `loft`.

mod events;
mod guards;
mod hook;
mod notices;
mod observations;
mod spec_state;
pub mod tools;
mod upgrade;

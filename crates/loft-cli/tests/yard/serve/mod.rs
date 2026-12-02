//! The page server, `loft yard serve`: its lifetime on the machine, who may reach it, the trees,
//! logs and events it serves, and what the page reads of them.

mod access;
pub(crate) mod consult;
mod delegation;
pub(crate) mod events;
mod lifetime;
mod logs;
mod modes;
mod networks;
pub(crate) mod page_data;
mod spelling;
mod subagents;
mod trees;
mod usage;

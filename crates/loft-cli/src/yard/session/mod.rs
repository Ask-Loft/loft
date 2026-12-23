//! What Yard knows of each session: the events its mod posts and their receipts, its token totals
//! and files, each agent's mode as the events give it, the guards that hold an agent to that mode,
//! what a tool call consults, the launcher of a session that is a T3 delegate's, the state an adapter keeps of a session, with the events it has yet
//! to post, and whether Yard Client acts for it at all.

pub mod adapter_state;
pub mod carry_on;
pub mod consult;
pub mod delegates;
pub mod digest;
pub mod event;
pub mod event_ids;
pub mod guard;
pub mod modes;
pub mod request;
pub mod session_files;
pub mod spec_state;
pub mod totals;
pub mod uses_loft;

//! What Yard knows of each session: the events its mod posts and their receipts, its token totals
//! and files, each agent's mode as the events give it, the guards that hold an agent to that mode,
//! what a tool call consults, the events the Codex adapter still holds, and whether Yard Client
//! acts for it at all.

pub mod carry_on;
pub mod codex_files;
pub mod consult;
pub mod digest;
pub mod event;
pub mod event_ids;
pub mod guard;
pub mod modes;
pub mod plan_end;
pub mod request;
pub mod session_files;
pub mod spec_state;
pub mod totals;
pub mod uses_loft;

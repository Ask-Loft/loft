//! Connected mode: the outbox, `loft yard flush` and its runs, `loft yard status`, the Codex
//! worker's flush and Yard Server's simulator against its contract.

mod codex_flush;
mod flush;
pub mod mode;
mod mode_safety;
mod server_contract;
mod server_e2e;
mod server_scenarios;
mod sessions;
mod status;

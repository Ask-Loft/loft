//! Connected mode: the outbox, the cleaning of what it holds, `loft yard flush` and its runs,
//! `loft yard backfill`, `loft yard status`, the Codex worker's flush and Yard Server's simulator
//! against its contract.

mod backfill;
mod cleaning;
mod codex_flush;
mod flush;
pub mod mode;
mod mode_safety;
mod server_companion;
mod server_contract;
mod server_e2e;
mod server_scenarios;
mod sessions;
pub mod sign_in;
mod sizes;
mod status;

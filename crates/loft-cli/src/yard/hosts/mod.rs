//! Each agent host's adapter, Claude Code's and Codex's, the translator of what a host's hook
//! reports, and the upgrade of what earlier adapters wrote.

pub mod claude;
pub mod codex;
pub mod doctor;
mod translator;
pub mod upgrade;

//! The plugin both local Copilot clients share, for the suite that holds its files and those that hold
//! what its skill teaches and what the clients make of it.

pub const PLUGIN: &str = "plugins/github-copilot/loft";

/// The command each of its hooks runs.
pub const HOOK: &str = "loft yard hook --provider github-copilot";

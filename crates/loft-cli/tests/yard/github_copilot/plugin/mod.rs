//! The plugin that both local Copilot clients share, `plugins/github-copilot/loft`: what its `yard`
//! skill teaches the agent, what the guide tells the person, and what the real clients do with it.

mod contract;
mod guide;
mod skill;

/// The versions the contracts run and the guide names: the Copilot CLI's, Visual Studio Code's and
/// that of the Copilot runtime it bundles.
const CLI_VERSION: &str = "1.0.129";
const CODE_VERSION: &str = "1.151.1";
const RUNTIME_VERSION: &str = "2.0.12-unstable.49385676310.g5d55d6d";

/// The commands by which the guide has the person turn the plugin off, and remove it, which the
/// contracts run.
const TURN_OFF: &str = "copilot plugin disable loft\n";
const REMOVE: &str = "copilot plugin uninstall loft\ncopilot plugin marketplace remove ask-loft\n";

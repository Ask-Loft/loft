//! The plugin that both local Copilot clients share, `plugins/github-copilot/loft`: what its `yard`
//! skill teaches the agent, what the guide tells the person, and what the real clients do with it.

mod contract;
mod desktop_contract;
mod guide;
mod skill;

use serde_json::{Value, json};

/// The versions the contracts run and the guide names: the Copilot CLI's, Visual Studio Code's and
/// that of the Copilot runtime it bundles.
const CLI_VERSION: &str = "1.0.129";
const CODE_VERSION: &str = "1.151.1";
const RUNTIME_VERSION: &str = "2.0.12-unstable.49385676310.g5d55d6d";

/// The versions of the GitHub Copilot app whose SDK `desktop_contract` drives, and of the Copilot CLI that
/// SDK is made for and starts there.
const DESKTOP_VERSION: &str = "1.8.0";
const DESKTOP_CLI_VERSION: &str = "1.0.126-4";

/// The commands by which the guide has the person turn the plugin off, and remove it, which the
/// contracts run.
const TURN_OFF: &str = "copilot plugin disable loft\n";
const REMOVE: &str = "copilot plugin uninstall loft\ncopilot plugin marketplace remove ask-loft\n";

/// The settings a project shares with Claude Code, which Copilot reads too, and those a person keeps for
/// themselves there, which count before them.
const SHARED: &str = ".claude/settings.json";
const LOCAL: &str = ".github/copilot/settings.local.json";

/// The settings by which the guide has a person leave the plugin out of one project.
fn opted_out() -> Value {
    json!({"enabledPlugins": {"loft@ask-loft": false}})
}

/// The settings by which the guide has a person take a project's plugin from `checkout`.
fn from_checkout(checkout: &str) -> Value {
    json!({
        "extraKnownMarketplaces":
            {"ask-loft": {"source": {"source": "directory", "path": checkout}}},
        "enabledPlugins": {"loft@ask-loft": true},
    })
}

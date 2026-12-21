//! Grok Build's two plugins, the hooks its Agents Window runs and the tool that installs them, for
//! the suites that hold their files and those that hold what the clients make of them.

/// The Agents Window's plugin, which holds skills alone.
pub const WINDOW_PLUGIN: &str = "plugins/grok-build/loft";

/// The Terminal UI's plugin, which holds that client's hooks too.
pub const TERMINAL_PLUGIN: &str = "plugins/grok-build-tui/loft";

/// The hooks a person puts into the Agents Window's own hooks file.
pub const WINDOW_HOOKS: &str = "plugins/grok-build/user-hooks.json";

#[cfg(unix)]
pub use homes::{HOOKS_TOOL, NAME, earlier_hooks, python, three_plugins, user_hooks};

#[cfg(unix)]
mod homes {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use serde_json::json;

    use super::{TERMINAL_PLUGIN, WINDOW_HOOKS, WINDOW_PLUGIN};
    use crate::common::snapshot::copy_tree;
    use crate::common::{isolate, workspace};

    /// The tool that puts those hooks there and takes them out.
    pub const HOOKS_TOOL: &str = "plugins/grok-build/user-hooks.py";

    /// The Agents Window plugin's name: its folder's under `~/.cursor/plugins/local`.
    pub const NAME: &str = "loft-grok-build";

    /// Runs the setup tool with `args` for the person whose home is `home`.
    pub fn user_hooks(home: &Path, args: &[&str]) -> Output {
        let mut command = python(home);
        command.arg(workspace().join(HOOKS_TOOL)).args(args);
        command.output().unwrap()
    }

    /// Python 3 for the person whose home is `home`.
    pub fn python(home: &Path) -> Command {
        let mut command = Command::new("python3");
        isolate(&mut command, home);
        command
    }

    /// Gives `home` the plugins of all three clients, each where its own client keeps it, and
    /// returns the Agents Window's.
    pub fn three_plugins(home: &Path) -> PathBuf {
        let own = home.join(".cursor/plugins/local").join(NAME);
        copy_tree(&workspace().join(WINDOW_PLUGIN), &own);
        let terminal = home.join(".grok/installed-plugins/loft-1");
        copy_tree(&workspace().join(TERMINAL_PLUGIN), &terminal);
        let claude = home.join(".claude/plugins/cache/ask-loft/loft/1");
        copy_tree(&workspace().join("plugins/claude/loft"), &claude);
        let installed = json!({"version": 2, "plugins": {"loft@ask-loft": [
            {"scope": "user", "installPath": claude, "version": "1"}
        ]}});
        let enabled = json!({"enabledPlugins": {"loft@ask-loft": true}});
        for (file, text) in [
            ("plugins/installed_plugins.json", installed),
            ("settings.json", enabled),
        ] {
            fs::write(home.join(".claude").join(file), text.to_string()).unwrap();
        }
        own
    }

    /// Gives the Agents Window's plugin at `own` the hooks an earlier version of it held, and
    /// returns their file.
    pub fn earlier_hooks(own: &Path) -> PathBuf {
        let hooks = own.join("hooks/hooks.json");
        fs::create_dir(hooks.parent().unwrap()).unwrap();
        fs::copy(workspace().join(WINDOW_HOOKS), &hooks).unwrap();
        hooks
    }
}

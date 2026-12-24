//! The plugin both local Copilot clients share, for the suite that holds its files and those that hold
//! what its skill teaches and what the clients make of it.

pub const PLUGIN: &str = "plugins/github-copilot/loft";

/// Where its hooks lie, in Copilot's own namespace.
pub const HOOKS: &str = "com.github.copilot/hooks";

/// The command each of its hooks comes to, once its launcher has found a `loft`.
pub const HOOK: &str = "loft yard hook --provider github-copilot";

/// What the launcher tells the agent as a session starts where no `loft` serves Copilot.
#[cfg(unix)]
pub const NOTICE: &str = "Yard is unavailable: the Loft plugin found no `loft` that serves GitHub \
    Copilot. Run no `loft yard` command. If this project uses Loft, tell the person to install or \
    update `loft`, to put it on the search path of the app that starts Copilot, and to start a new \
    session. Otherwise go on without Yard.";

/// The command the plugin registers for `event` on Unix: its launcher, by the variable in which Copilot
/// names the plugin's folder.
pub fn registered(event: &str) -> String {
    format!(r#"sh "$COPILOT_PLUGIN_ROOT/{HOOKS}/run-loft.sh" {event}"#)
}

/// The command it registers for every event on Windows, in `PowerShell`: it reads what Copilot gives it,
/// says nothing and succeeds.
pub const INERT: &str = "[void][Console]::In.ReadToEnd(); exit 0";

/// The script of a `loft` that tells its version as the one under test does, and else runs `script`.
#[cfg(unix)]
pub fn loft_that(script: &str) -> String {
    let format = loftspec::FORMAT;
    format!(
        "if [ \"$*\" = --version ]; then\n  \
         printf 'loft 1.0.0\\nformat {format}\\nalgorithm sha256-jcs/1\\n'\n  exit\nfi\n{script}"
    )
}

/// Writes a stand-in for a program at `file`, which runs the shell script `script`.
#[cfg(unix)]
pub fn stand_in(file: &std::path::Path, script: &str) {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

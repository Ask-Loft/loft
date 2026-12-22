//! Grok Build's two plugins, the hooks its Agents Window runs and the tool that installs them, for
//! the suites that hold their files and those that hold what the clients make of them.

/// The Agents Window's plugin, which holds skills alone.
pub const WINDOW_PLUGIN: &str = "plugins/grok-build/loft";

/// The Terminal UI's plugin, which holds that client's hooks too.
pub const TERMINAL_PLUGIN: &str = "plugins/grok-build-tui/loft";

/// The hooks a person puts into the Agents Window's own hooks file.
pub const WINDOW_HOOKS: &str = "plugins/grok-build/user-hooks.json";

#[cfg(target_os = "macos")]
pub use homes::NAME;
#[cfg(unix)]
pub use homes::{
    HOOKS_TOOL, claude_settings, earlier_hooks, hooks_files, python, three_plugins, user_hooks,
};

#[cfg(unix)]
mod homes {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use serde_json::{Value, json};

    use super::{TERMINAL_PLUGIN, WINDOW_HOOKS, WINDOW_PLUGIN};
    use crate::common::snapshot::copy_tree;
    use crate::common::yard::events::merged;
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

    /// Claude Code's settings whose turn's end runs `hook`, in a form the Agents Window imports.
    pub fn claude_settings(hook: &Value) -> String {
        json!({"hooks": {"Stop": [{"matcher": "", "hooks": [hook]}]}}).to_string()
    }

    /// Hooks files by whether the Agents Window takes them, by what its 3.35.11 holds each to: it
    /// drops a file whole for one entry it cannot read. Each registers `true` for `sessionEnd`.
    pub fn hooks_files() -> Vec<(bool, String)> {
        let whole = |version: Value, more: Value| {
            let hooks = merged(json!({"sessionEnd": [{"command": "true"}]}), &more);
            json!({"version": version, "hooks": hooks}).to_string()
        };
        let stop = |entry: Value| whole(json!(1), json!({"stop": [entry]}));
        let entry = |field: &str, value: Value| stop(json!({"command": "true", field: value}));
        let prompt = |field: &str, value: Value| {
            let mut entry = json!({"type": "prompt", "prompt": "Is this safe?"});
            entry[field] = value;
            stop(entry)
        };
        let url = |url: &str| stop(json!({"command": "ping URL"})).replace("URL", url);
        let taken = [
            whole(json!(2), json!({})),
            whole(json!(1.0), json!({})),
            whole(
                json!(1),
                EVENTS
                    .map(|event| (event.to_owned(), json!([])))
                    .into_iter()
                    .collect(),
            ),
            entry("type", json!("command")),
            entry("matcher", json!("*")),
            entry("matcher", json!("^(Shell|Write)$")),
            entry("timeout", json!(0.5)),
            entry("loop_limit", json!(null)),
            entry("loop_limit", json!(3)),
            entry("failClosed", json!(false)),
            entry("anything", json!(null)),
            prompt("model", json!("a-model")),
            prompt("command", json!(7)),
            // The client takes out what follows `//`, and `/*` up to `*/`, before it reads the JSON,
            // in a string too.
            entry("command", json!("ls src/*.rs")),
            url(r"https:\/\/example.org"),
        ];
        let dropped = [
            whole(json!(0), json!({})),
            whole(json!(1.5), json!({})),
            whole(json!("huge"), json!({})).replace("\"huge\"", &"9".repeat(400)),
            whole(json!(true), json!({})),
            whole(json!("1"), json!({})),
            whole(json!(null), json!({})),
            "{\"hooks\": {\"sessionEnd\": [{\"command\": \"true\"}]}}".to_owned(),
            whole(json!(1), json!({"onStop": []})),
            whole(json!(1), json!({"stop": {}})),
            stop(json!("true")),
            stop(json!({"matcher": "", "hooks": [{"type": "command", "command": "true"}]})),
            entry("type", json!("http")),
            entry("type", json!(null)),
            entry("command", json!(7)),
            entry("matcher", json!(null)),
            entry("matcher", json!("(")),
            entry("timeout", json!(0)),
            entry("timeout", json!("5")),
            entry("timeout", json!(true)),
            entry("timeout", json!(null)),
            entry("loop_limit", json!(0)),
            entry("loop_limit", json!(1.5)),
            entry("failClosed", json!("yes")),
            stop(json!({"type": "prompt", "command": "true"})),
            prompt("prompt", json!(" ")),
            prompt("model", json!("")),
            prompt("model", json!(null)),
            url("https://example.org"),
        ];
        let taken = taken.into_iter().map(|text| (true, text));
        taken
            .chain(dropped.into_iter().map(|text| (false, text)))
            .collect()
    }

    /// Every event of the Agents Window but `sessionEnd`.
    const EVENTS: [&str; 20] = [
        "beforeShellExecution",
        "beforeMCPExecution",
        "afterShellExecution",
        "afterMCPExecution",
        "beforeReadFile",
        "afterFileEdit",
        "beforeTabFileRead",
        "afterTabFileEdit",
        "stop",
        "beforeSubmitPrompt",
        "afterAgentResponse",
        "afterAgentThought",
        "sessionStart",
        "preCompact",
        "subagentStart",
        "subagentStop",
        "preToolUse",
        "postToolUse",
        "postToolUseFailure",
        "workspaceOpen",
    ];
}

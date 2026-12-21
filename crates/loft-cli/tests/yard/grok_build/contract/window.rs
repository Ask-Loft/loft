//! The Agents Window's plugin in the installed application, on demand: the application's own loader
//! reads the committed plugin from a scratch home, and each command it takes from it is run as the
//! client's documentation says it runs one. Run it with
//!
//! ```sh
//! LOFT_GROK_CONTRACT_APP="/Applications/Grok Build.app" cargo nextest run -p loft-cli \
//!   --run-ignored only -E 'test(/yard::grok_build::contract::window::/)'
//! ```
//!
//! The application is never started: that a live window delivers its hooks, shows its agent the
//! context and keeps a refused call from running is unverified.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use super::super::native::{Client, Tool};
use super::super::{WINDOW, WINDOW_VERSION, agent_shell, open, root, state};
use crate::common::snapshot::copy_tree;
use crate::common::yard::Yard;
use crate::common::{isolate, stderr, workspace};

/// The plugin's name in the client: its folder's under `~/.cursor/plugins/local`.
const NAME: &str = "loft-grok-build";

/// What the application at `LOFT_GROK_CONTRACT_APP` loads from `home`, with the plugins of other
/// tools or without them. Node's permissions keep the application's code from writing a file and
/// from starting a program, and it is given no module that reaches the network.
fn loaded(home: &Path, work: &Path, third_party: bool) -> Value {
    let named = std::env::var_os("LOFT_GROK_CONTRACT_APP").map(PathBuf::from);
    let application = named.unwrap_or_else(|| "/Applications/Grok Build.app".into());
    let mut command = Command::new("node");
    isolate(&mut command, home);
    let output = command
        .args(["--permission", "--allow-fs-read=*", "--no-warnings"])
        .arg(workspace().join("crates/loft-cli/tests/yard/grok_build/contract/window.cjs"))
        .args([&application, home, work])
        .arg(third_party.to_string())
        .env("PATH", std::env::var_os("PATH").unwrap())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        loaded["version"], WINDOW_VERSION,
        "review the contract's pin"
    );
    loaded
}

/// The names of the plugins `loaded` holds.
fn names(loaded: &Value) -> Vec<&str> {
    let plugins = loaded["plugins"].as_array().unwrap().iter();
    plugins
        .map(|plugin| plugin["name"].as_str().unwrap())
        .collect()
}

/// A home with the three plugins, each where its own client keeps it.
fn three_plugins(home: &Path) -> PathBuf {
    let plugins = workspace().join("plugins");
    let own = home.join(".cursor/plugins/local").join(NAME);
    copy_tree(&plugins.join("grok-build/loft"), &own);
    let terminal = home.join(".grok/installed-plugins/loft-1");
    copy_tree(&plugins.join("grok-build-tui/loft"), &terminal);
    let claude = home.join(".claude/plugins/cache/ask-loft/loft/1");
    copy_tree(&plugins.join("claude/loft"), &claude);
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

/// The client's object for `event` of a conversation in the scratch tree.
fn hook(yard: &Yard, event: &str) -> Value {
    let (client, tool) = (Client::Window, Tool::Runs("true"));
    match event {
        "sessionStart" => client.start(yard, "s2"),
        "beforeSubmitPrompt" => client.prompt(yard, "s2", "turn-one"),
        "preToolUse" => client.begins(yard, "s2", "t1", tool),
        "postToolUse" => client.ends(yard, "s2", "t1", tool, false),
        "postToolUseFailure" => client.ends(yard, "s2", "t1", tool, true),
        "stop" => client.stop(yard, "s2", "turn-one"),
        "sessionEnd" => client.session_end(yard, "s2"),
        _ => panic!("{event}"),
    }
}

/// Runs `command`, one the client took from the plugin at `plugin`, through the shell in the
/// plugin's folder, as the client's documentation says it runs a plugin's hook.
fn run(yard: &Yard, plugin: &Path, command: &str, hook: &Value) -> Value {
    let input = yard.scratch.home().join("hook.json");
    fs::write(&input, hook.to_string()).unwrap();
    let line = format!("{command} < '{}'", input.display());
    let output = agent_shell(yard, env!("CARGO_BIN_EXE_loft"), &line, None)
        .current_dir(plugin)
        .output()
        .unwrap();
    assert!(output.status.success(), "{hook}: {}", stderr(&output));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
#[ignore = "requires Grok Build's application 3.35.11, named by LOFT_GROK_CONTRACT_APP or in /Applications, and Node; reads it and never starts it"]
fn the_real_agents_window_loads_its_own_plugin_s_hooks_once_and_none_once_it_is_removed() {
    let yard = open();
    let home = yard.scratch.home().canonicalize().unwrap();
    let work = PathBuf::from(root(&yard));
    let own = three_plugins(&home);
    // The Claude Code plugin's hooks come too, unless the person leaves other tools' plugins out.
    assert_eq!(names(&loaded(&home, &work, true)), ["loft", NAME]);
    let alone = loaded(&home, &work, false);
    assert_eq!(names(&alone), [NAME]);
    let plugin = &alone["plugins"][0];
    assert_eq!(plugin["source"], "user-local");
    assert_eq!(plugin["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        plugin["skills"],
        json!(["skills/loft-spec/SKILL.md", "skills/yard/SKILL.md"])
    );
    let hooks = plugin["hooks"]["config"]["hooks"].as_object();
    let hooks = hooks.unwrap_or_else(|| panic!("{plugin}"));
    assert_eq!(hooks.len(), 7, "{hooks:?}");
    let answer = |event: &str| {
        let [entry] = hooks[event].as_array().unwrap().as_slice() else {
            panic!("{event} has one hook");
        };
        let command = entry["command"].as_str().unwrap();
        run(&yard, &own, command, &hook(&yard, event))
    };
    let told = answer("sessionStart")["additional_context"].to_string();
    assert!(told.contains("--host grok-build --session=s2"), "{told}");
    assert_eq!(answer("beforeSubmitPrompt"), json!({"continue": true}));
    assert_eq!(answer("preToolUse"), Client::Window.allowed());
    for event in ["postToolUse", "postToolUseFailure", "stop", "sessionEnd"] {
        assert_eq!(answer(event), json!({}), "{event}");
    }
    assert!(state(&yard, WINDOW, "s2")["events"].is_array());

    // The client takes a copy, and passes over a link to a checkout elsewhere.
    fs::remove_dir_all(&own).unwrap();
    symlink(workspace().join("plugins/grok-build/loft"), &own).unwrap();
    let linked = loaded(&home, &work, false);
    assert_eq!(names(&linked), [""; 0]);
    let said = linked["said"].to_string();
    assert!(said.contains("rejected: symlink target"), "{said}");
    fs::remove_file(&own).unwrap();
    assert_eq!(names(&loaded(&home, &work, false)), [""; 0]);
    assert_eq!(names(&loaded(&home, &work, true)), ["loft"]);
}

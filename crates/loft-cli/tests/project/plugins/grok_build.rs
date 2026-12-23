//! The plugins of Grok Build's two local clients, each for one client alone: the Agents Window
//! reads its manifest at `.cursor-plugin/plugin.json` and the Terminal UI at the plugin's root.
//! The Terminal UI's plugin registers `loft yard hook --provider grok-build` once for each event
//! its client serves. The Agents Window's registers none, since that client lists a plugin's hooks
//! and runs none of them: its hooks are defined beside the plugin, for the person's own hooks file.
//! Neither plugin shares a name with the Claude Code plugin, which both clients can load too, and
//! nothing else in the repository installs a hook.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::{CLAUDE_ROOT, read};
use crate::common::skill::markdown::{spans, table};
use crate::common::snapshot::snapshot;
use crate::common::yard::grok_build::{TERMINAL_PLUGIN, WINDOW_HOOKS, WINDOW_PLUGIN};
use crate::common::{Scratch, stderr, workspace};

/// The command every hook runs.
pub(super) const HOOK: &str = "loft yard hook --provider grok-build";

/// One of the two clients.
struct Client {
    plugin: &'static str,
    /// The file that defines its hooks.
    hooks: &'static str,
    /// Its column in the guide's table of both clients' events.
    column: usize,
    /// An event it has and the provider's hook does not serve.
    other: &'static str,
}

const WINDOW: Client = Client {
    plugin: WINDOW_PLUGIN,
    hooks: WINDOW_HOOKS,
    column: 1,
    other: "preCompact",
};

const TERMINAL: Client = Client {
    plugin: TERMINAL_PLUGIN,
    hooks: "plugins/grok-build-tui/loft/hooks/hooks.json",
    column: 2,
    other: "PreCompact",
};

impl Client {
    /// The events the guide says its hook serves.
    fn served(&self) -> BTreeSet<String> {
        let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
        let table = table(&guide, "");
        assert_eq!(table.header, ["", "Agents Window", "Terminal UI"]);
        let names = table.rows.iter().flat_map(|row| spans(&row[self.column]));
        names.map(ToOwned::to_owned).collect()
    }

    /// The events its hooks are registered for, each with its entries.
    fn registered(&self) -> Map<String, Value> {
        read(self.hooks)["hooks"].as_object().unwrap().clone()
    }

    fn events(&self) -> BTreeSet<String> {
        self.registered().keys().cloned().collect()
    }
}

#[test]
fn the_agents_window_user_hooks_run_the_hook_once_for_each_event_of_their_client() {
    // The client drops the hooks of a file without a version.
    assert_eq!(read(WINDOW_HOOKS)["version"], 1);
    assert_eq!(WINDOW.events(), WINDOW.served());
    assert_eq!(WINDOW.events().len(), 7);
    for (event, entries) in WINDOW.registered() {
        assert_eq!(
            entries,
            json!([{"type": "command", "command": HOOK, "timeout": 10}]),
            "{event}"
        );
    }
}

#[test]
fn the_terminal_ui_plugin_registers_the_hook_once_for_each_event_of_its_client() {
    assert_eq!(TERMINAL.events(), TERMINAL.served());
    assert_eq!(TERMINAL.events().len(), 9);
    for (event, groups) in TERMINAL.registered() {
        assert_eq!(
            groups,
            json!([{"hooks": [{"type": "command", "command": HOOK, "timeout": 10}]}]),
            "{event}"
        );
    }
}

/// The name a session of `client` gives `event` in its hook objects.
fn spoken(client: &Client, event: &str) -> Value {
    if client.plugin == WINDOW_PLUGIN {
        return json!({"hook_event_name": event});
    }
    let mut name = String::new();
    for letter in event.chars() {
        if letter.is_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(letter.to_ascii_lowercase());
    }
    json!({"hookEventName": name, "hook_event_name": event})
}

#[test]
fn the_provider_serves_each_registered_event_and_passes_over_an_event_none_registers() {
    let scratch = Scratch::empty();
    let run = |hook: &Value| {
        let input = scratch.0.join("hook.json");
        fs::write(&input, hook.to_string()).unwrap();
        let input = input.display().to_string();
        let mut args: Vec<&str> = HOOK.split(' ').skip(1).collect();
        args.extend(["--input", &input]);
        scratch.loft(&args)
    };
    // A served event is refused without its session; any other is answered without a look at it.
    for client in [WINDOW, TERMINAL] {
        for event in client.events() {
            let output = run(&spoken(&client, &event));
            assert_eq!(output.status.code(), Some(1), "{event}");
        }
        let output = run(&spoken(&client, client.other));
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(output.stdout, b"{}\n", "{}", client.other);
    }
}

#[test]
fn each_manifest_names_its_client_s_plugin_apart_from_every_other_and_describes_it() {
    let manifests = [
        format!("{WINDOW_PLUGIN}/.cursor-plugin/plugin.json"),
        format!("{TERMINAL_PLUGIN}/plugin.json"),
        format!("{CLAUDE_ROOT}/.claude-plugin/plugin.json"),
    ];
    let names = manifests
        .iter()
        .map(|path| read(path)["name"].as_str().unwrap().to_owned());
    let names: Vec<String> = names.collect();
    assert_eq!(names, ["loft-grok-build", "loft-grok-build-tui", "loft"]);
    for path in &manifests[..2] {
        let manifest = read(path);
        for field in ["description", "author", "repository", "license"] {
            assert!(!manifest[field].is_null(), "{path} {field}");
        }
        // Each client finds both by itself, and a path here would replace what it finds.
        for found in ["hooks", "skills"] {
            assert!(manifest.get(found).is_none(), "{path} {found}");
        }
    }
}

#[test]
fn the_agents_window_plugin_holds_skills_and_no_hook_and_neither_holds_another_client_s_files() {
    for (root, expected) in [
        (WINDOW_PLUGIN, &[".cursor-plugin/plugin.json"][..]),
        (TERMINAL_PLUGIN, &["hooks/hooks.json", "plugin.json"]),
    ] {
        let files = snapshot(&workspace().join(root));
        let own = files.keys().filter(|path| !path.starts_with("skills"));
        let own: Vec<String> = own.map(|path| path.replace('\\', "/")).collect();
        assert_eq!(own, expected, "{root}");
        for path in files.keys() {
            assert!(!path.contains("agents"), "{root}/{path}");
        }
    }
}

/// The files through which a client would find a hook of the project itself.
const SHARED: [&str; 4] = [
    ".cursor/hooks.json",
    ".grok/hooks",
    ".grok/plugins",
    ".cursor/plugins",
];

#[test]
fn the_repository_registers_no_grok_build_hook_but_the_terminal_ui_plugin_s() {
    for path in SHARED {
        assert!(!workspace().join(path).exists(), "{path}");
    }
    for hooks in [
        format!("{CLAUDE_ROOT}/hooks/hooks.json"),
        "plugins/codex/loft/hooks/hooks.json".to_owned(),
    ] {
        assert!(!read(&hooks).to_string().contains("grok"), "{hooks}");
    }
}

/// The files and directories a Grok Build client keeps in `home`, or in a project.
fn grok(root: &Path) -> Vec<&'static str> {
    [".grok", ".cursor"]
        .into_iter()
        .filter(|name| root.join(name).exists())
        .collect()
}

#[test]
fn neither_loft_init_nor_loft_skill_install_touches_a_file_of_grok_build() {
    for args in [&["init"][..], &["skill", "install"]] {
        let scratch = Scratch::empty();
        let trust = scratch.home().join(".grok/trusted_folders.toml");
        fs::create_dir_all(trust.parent().unwrap()).unwrap();
        fs::write(&trust, "kept").unwrap();
        let output = scratch.loft(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        assert_eq!(grok(&scratch.0), [""; 0], "{args:?}");
        assert_eq!(grok(&scratch.home()), [".grok"], "{args:?}");
        let kept = snapshot(&scratch.home().join(".grok"));
        assert_eq!(kept.len(), 1, "{args:?}");
        assert_eq!(kept["trusted_folders.toml"], b"kept", "{args:?}");
        let written = snapshot(&scratch.0);
        let named = written.iter().find(|(_, bytes)| {
            let text = String::from_utf8_lossy(bytes);
            text.contains("--provider grok-build") || text.contains("loft-grok-build")
        });
        assert!(
            named.is_none(),
            "{args:?} {:?}",
            named.map(|(path, _)| path)
        );
    }
}

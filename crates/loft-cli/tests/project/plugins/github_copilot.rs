//! The plugin the Copilot CLI and the Copilot runtime in Visual Studio Code share: one Agent Plugins
//! 1.0 package, whose hooks lie in Copilot's own namespace since the format defines none. Copilot
//! looks for a marketplace in `.github/plugin/` before `.claude-plugin/`, so `loft@ask-loft`, which a
//! project may enable for Claude Code in a file Copilot reads too, names this plugin there. Nothing
//! else in the repository registers its hook, and neither `loft init` nor `loft skill install` does.

use std::fs;

use serde_json::{Value, json};

use super::{CLAUDE_ROOT, read};
use crate::common::snapshot::snapshot;
use crate::common::yard::github_copilot::{HOOK, PLUGIN};
use crate::common::{Scratch, stderr, workspace};

const MARKETPLACE: &str = ".github/plugin/marketplace.json";

/// The events the provider serves, by the names whose hooks give it the objects it reads.
const EVENTS: [&str; 7] = [
    "PostToolUse",
    "PostToolUseFailure",
    "PreToolUse",
    "SessionEnd",
    "SessionStart",
    "Stop",
    "UserPromptSubmit",
];

fn hooks() -> Value {
    read(&format!("{PLUGIN}/com.github.copilot/hooks/hooks.json"))
}

#[test]
fn copilot_s_marketplace_lists_the_plugin_loft_and_claude_code_s_still_lists_its_own() {
    let marketplace = read(MARKETPLACE);
    assert_eq!(marketplace["name"], "ask-loft");
    assert!(marketplace["owner"]["name"].is_string());
    let [entry] = marketplace["plugins"].as_array().unwrap().as_slice() else {
        panic!("one plugin");
    };
    assert_eq!(entry["name"], "loft");
    assert_eq!(entry["source"], format!("./{PLUGIN}"));
    // The manifest alone says the version, so that no second one can fall behind.
    assert!(entry.get("version").is_none());
    let claude = read(".claude-plugin/marketplace.json");
    assert_eq!(claude["name"], marketplace["name"]);
    assert_eq!(claude["plugins"][0]["name"], entry["name"]);
    assert_eq!(claude["plugins"][0]["source"], format!("./{CLAUDE_ROOT}"));
    // Copilot takes the first it finds, and looks in these before `.github/plugin/`.
    for earlier in ["marketplace.json", ".plugin/marketplace.json"] {
        assert!(!workspace().join(earlier).exists(), "{earlier}");
    }
}

#[test]
fn the_copilot_manifest_declares_agent_plugins_1_0_and_only_the_fields_the_format_defines() {
    let manifest = read(&format!("{PLUGIN}/plugin.json"));
    assert_eq!(
        manifest["$schema"],
        "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"
    );
    assert_eq!(manifest["name"], "loft");
    let mut fields: Vec<&String> = manifest.as_object().unwrap().keys().collect();
    fields.sort();
    // A path to the hooks or the skills is no field of the format: each lies where it says.
    assert_eq!(
        fields,
        [
            "$schema",
            "author",
            "description",
            "homepage",
            "keywords",
            "license",
            "name",
            "repository",
            "version"
        ]
    );
}

#[test]
fn the_copilot_plugin_registers_the_provider_s_hook_once_for_each_event_it_serves() {
    let hooks = hooks();
    assert_eq!(hooks["version"], 1);
    let registered = hooks["hooks"].as_object().unwrap();
    let mut events: Vec<&String> = registered.keys().collect();
    events.sort();
    assert_eq!(events, EVENTS);
    for (event, entries) in registered {
        // No time of its own: Copilot lets a call go on whose hook ran out of time.
        let once = json!([{"type": "command", "command": HOOK}]);
        assert_eq!(entries, &once, "{event}");
    }
}

#[test]
fn the_provider_serves_each_event_the_copilot_plugin_registers_and_passes_over_another() {
    let scratch = Scratch::empty();
    let run = |event: &str| {
        let input = scratch.0.join("hook.json");
        fs::write(&input, json!({ "hook_event_name": event }).to_string()).unwrap();
        let input = input.display().to_string();
        let mut args: Vec<&str> = HOOK.split(' ').skip(1).collect();
        args.extend(["--input", &input]);
        scratch.loft(&args)
    };
    // A served event is refused without its session; any other is answered without a look at it.
    for event in hooks()["hooks"].as_object().unwrap().keys() {
        assert_eq!(run(event).status.code(), Some(1), "{event}");
    }
    let output = run("PreCompact");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(output.stdout, b"{}\n");
}

#[test]
fn the_copilot_plugin_holds_its_manifest_its_hooks_and_two_skills_and_no_other_host_s_files() {
    let files = snapshot(&workspace().join(PLUGIN));
    let files: Vec<String> = files.keys().map(|path| path.replace('\\', "/")).collect();
    let own = files.iter().filter(|path| !path.starts_with("skills/"));
    let own: Vec<&String> = own.collect();
    assert_eq!(own, ["com.github.copilot/hooks/hooks.json", "plugin.json"]);
    for path in files.iter().filter(|path| path.starts_with("skills/")) {
        let skill = path.starts_with("skills/loft-spec/") || path.starts_with("skills/yard/");
        assert!(skill, "{path}");
        assert!(!path.contains("agents") && !path.contains("host"), "{path}");
    }
}

/// The files through which Copilot would find a hook, or a plugin to turn on, in the project itself.
const PROJECT: [&str; 3] = [".github/hooks", ".github/copilot", ".claude/settings.json"];

#[test]
fn nothing_else_in_the_repository_registers_the_copilot_hook() {
    for path in PROJECT {
        assert!(!workspace().join(path).exists(), "{path}");
    }
    let plugins = snapshot(&workspace().join("plugins"));
    let plugins = plugins.iter().map(|(path, text)| {
        let path = format!("plugins/{}", path.replace('\\', "/"));
        (path, String::from_utf8_lossy(text))
    });
    let named = plugins.filter(|(path, text)| path.ends_with("hooks.json") && text.contains(HOOK));
    let named: Vec<String> = named.map(|(path, _)| path).collect();
    assert_eq!(
        named,
        [format!("{PLUGIN}/com.github.copilot/hooks/hooks.json")]
    );
}

#[test]
fn neither_loft_init_nor_loft_skill_install_installs_the_copilot_plugin_or_changes_a_hook() {
    // Copilot runs the hooks of the project's Claude Code settings beside its own.
    let own = json!({"Stop": [{"hooks": [{"type": "command", "command": "true"}]}]});
    for args in [&["init"][..], &["skill", "install"]] {
        let scratch = Scratch::empty();
        let copilot = scratch.home().join(".copilot");
        let settings = scratch.0.join(".claude/settings.json");
        for (file, text) in [
            (copilot.join("settings.json"), "kept".to_owned()),
            (settings.clone(), json!({ "hooks": own }).to_string()),
        ] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, text).unwrap();
        }
        let output = scratch.loft(args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        let kept = snapshot(&copilot);
        assert_eq!(kept.len(), 1, "{args:?}");
        assert_eq!(kept["settings.json"], b"kept", "{args:?}");
        assert!(!scratch.0.join(".github").exists(), "{args:?}");
        let written: Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!(written["hooks"], own, "{args:?}");
        for (path, bytes) in snapshot(&scratch.0) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("github-copilot"), "{args:?} {path}");
        }
    }
}

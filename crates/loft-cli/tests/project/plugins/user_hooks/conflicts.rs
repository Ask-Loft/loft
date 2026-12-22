//! The other ways the client could run Loft's hook, each reported and left as it is: in the hooks
//! file itself, in an earlier copy of the plugin and in Claude Code's settings.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use serde_json::json;

use super::{HOOK, Home, read, with};
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::grok_build::{
    WINDOW_HOOKS, claude_settings, earlier_hooks, three_plugins,
};

#[test]
fn another_way_to_run_the_hook_is_reported_and_neither_joined_by_a_second_nor_deleted() {
    let path = format!("/opt/loft/bin/{HOOK}");
    let cases = [
        ("sessionStart", json!({"command": path})),
        (
            "sessionStart",
            json!({"command": "loft yard hook --provider=grok-build"}),
        ),
        ("preToolUse", json!({"command": HOOK, "matcher": "Shell"})),
        ("stop", json!({"command": "loft yard claude hook"})),
        ("stop", json!({"command": "~/bin/loft-yard-hook.sh"})),
        // An event the tool gives no hook.
        ("preCompact", json!({"command": HOOK})),
    ];
    for (event, entry) in cases {
        let home = Home::holding(with(event, &entry));
        let said = home.refuses("install");
        assert!(said.contains(event), "{said}");
        assert!(said.contains(entry["command"].as_str().unwrap()), "{said}");
        // Removal takes out the tool's own and says which it left.
        let mut both = read(WINDOW_HOOKS);
        both["hooks"][event] = json!([entry]);
        let home = Home::holding(both.to_string());
        let output = home.run(&["remove"]);
        assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
        assert!(stderr(&output).contains(event), "{}", stderr(&output));
        let hooks = home.held()["hooks"].as_object().unwrap().clone();
        for (held, entries) in hooks {
            let left = if held == event {
                json!([entry])
            } else {
                json!([])
            };
            assert_eq!(entries, left, "{held}");
        }
    }
    // The tool's own command twice for one event would run twice.
    let twice = json!({"version": 1, "hooks": {"stop": [{"command": HOOK}, {"command": HOOK}]}});
    let home = Home::holding(twice.to_string());
    assert!(home.refuses("install").contains("stop"));
    home.does("remove");
    assert_eq!(home.held(), json!({"version": 1, "hooks": {"stop": []}}));
    // A command that only speaks of a yard is the person's own.
    let home = Home::holding(with("stop", &json!({"command": "yard-lights hook"})));
    home.does("install");
}

#[test]
fn an_earlier_copy_of_the_plugin_with_hooks_of_its_own_is_replaced_before_the_hooks_are_installed()
{
    let home = Home::new();
    // An earlier version of the plugin registered the same hooks itself.
    let earlier = earlier_hooks(&three_plugins(&home.0.home()));
    let said = home.refuses("install");
    let named = format!("{}: {HOOK}", earlier.display());
    assert!(said.contains(&named), "{said}");
    fs::remove_dir_all(earlier.parent().unwrap()).unwrap();
    // Neither the Terminal UI's plugin nor Claude Code's stands in the way, and none is touched.
    let before = snapshot(&home.0.home());
    home.does("install");
    let mut after = snapshot(&home.0.home());
    assert!(after.remove(".cursor/hooks.json").is_some());
    assert_eq!(after, before);
}

#[test]
fn a_hook_in_claude_code_s_settings_is_found_by_its_command_and_its_arguments() {
    let other = HOOK.replace("loft", "/opt/loft");
    let arguments = ["yard", "hook", "--provider", "grok-build"];
    for hook in [
        json!({"type": "command", "command": other}),
        json!({"type": "command", "command": "/opt/loft", "args": arguments}),
    ] {
        let home = Home::new();
        home.put(".claude/settings.json", claude_settings(&hook));
        let said = home.refuses("install");
        let named = format!(".claude/settings.json: {other}");
        assert!(said.contains(&named), "{said}");
    }
    // A prompt runs no command, and Claude Code's own hook is not this client's.
    for hook in [
        json!({"type": "prompt", "prompt": "Safe?", "command": other}),
        json!({"type": "command", "command": "loft yard claude hook"}),
    ] {
        let home = Home::new();
        home.put(".claude/settings.json", claude_settings(&hook));
        home.does("install");
    }
}

#[test]
fn a_file_that_cannot_be_read_for_conflicts_is_named_and_stops_an_install_only_where_it_may_be_loft_s()
 {
    let plugin = |name: &str| format!(".cursor/plugins/local/{name}/hooks/hooks.json");
    let commented = format!("// mine\n{}", with("stop", &json!({"command": HOOK})));
    // A copy of Loft's plugin, or any file that names its hook, may run it.
    for (path, text) in [
        (plugin("loft-grok-build"), "{".to_owned()),
        (plugin("renamed"), commented.clone()),
        (".claude/settings.json".to_owned(), commented),
    ] {
        let home = Home::new();
        home.put(&path, text);
        let said = home.refuses("install");
        assert!(said.contains(&path), "{said}");
    }
    let home = Home::new();
    let path = plugin("loft-grok-build");
    home.put(&path, "{}");
    let closed = |mode| fs::set_permissions(home.at(&path), fs::Permissions::from_mode(mode));
    closed(0o000).unwrap();
    let output = home.run(&["install"]);
    closed(0o600).unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(stderr(&output).contains(&path), "{}", stderr(&output));
    assert!(!home.hooks().exists());

    // Any other is named, since nobody can say what it holds, and does not stand in the way.
    let home = Home::new();
    home.put(&plugin("another"), "{");
    home.put(".claude/settings.json", "{");
    home.put(".cursor/plugins/local/.DS_Store", "");
    fs::create_dir(home.at(".cursor/plugins/local/no-hooks")).unwrap();
    let output = home.run(&["install"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let said = stderr(&output);
    for path in [&plugin("another"), ".claude/settings.json"] {
        assert!(said.contains(path), "{said}");
    }
    assert_eq!(said.lines().count(), 2, "{said}");
}

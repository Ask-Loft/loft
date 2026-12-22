//! The guide's section on GitHub Copilot: how a person installs the plugin for both local clients,
//! keeps one set of its hooks, checks it, and turns it off or removes it, which versions the contracts
//! ran, and what the hooks cannot do.

use std::fs;

use serde_json::{Value, json};

use super::{CLI_VERSION, CODE_VERSION, REMOVE, RUNTIME_VERSION, TURN_OFF};
use crate::common::skill::disclosure::single_spaced;
use crate::common::skill::markdown::{blocks, shell_blocks};
use crate::common::yard::github_copilot::PLUGIN;
use crate::common::{Scratch, stdout, workspace};

fn section() -> String {
    let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
    let section = guide.split("### GitHub Copilot\n").nth(1).unwrap();
    section.split("\n## ").next().unwrap().to_owned()
}

/// Asserts that the section says each of `phrases`.
fn says(phrases: &[&str]) {
    let guide = single_spaced(&section());
    for phrase in phrases {
        assert!(guide.contains(phrase), "the guide omits: {phrase}");
    }
}

#[test]
fn the_guide_installs_the_plugin_from_a_checkout_for_both_clients_and_leaves_trust_to_the_person() {
    let section = section();
    let install = shell_blocks(&section)[0];
    assert_eq!(
        install,
        "copilot plugin marketplace add \"$PWD/loft\"\ncopilot plugin install loft@ask-loft\n"
    );
    says(&[
        "Have `loft` on the search path the client gives its hooks",
        "at the version `loft --version` prints",
        "Copilot loads the plugin from that checkout, so keep the folder where it is",
        "The Copilot harness in Visual Studio Code reads the same home",
        "Installing it is your consent to its hooks",
        "asks whether you trust a folder",
        "Loft neither installs the plugin nor answers a trust question for you",
    ]);
}

#[test]
fn the_guide_keeps_one_set_of_hooks_beside_claude_code_s_and_one_set_up_by_hand() {
    says(&[
        "Copilot runs the hooks of every place it reads",
        "If you registered the hook by hand before, remove it",
        "Copilot also reads a project's `.claude/settings.json`",
        "both plugins are named `loft@ask-loft`",
        "A project pinned to a release from before this plugin",
        "Other hooks in that file are yours",
        "takes a project's own skill before a plugin's of the same name",
    ]);
    // What leaves the plugin out of one project is a file Copilot reads.
    let section = section();
    let settings = blocks(&section, "json")[0];
    let settings: Value = serde_json::from_str(settings).unwrap();
    assert_eq!(
        settings,
        json!({"enabledPlugins": {"loft@ask-loft": false}})
    );
}

#[test]
fn the_guide_s_search_names_each_file_that_registers_the_hook_a_second_time() {
    let section = section();
    let search = shell_blocks(&section);
    let search = search.iter().find(|block| block.starts_with("grep "));
    let search = search.expect("the guide's search");
    let scratch = Scratch::empty();
    let find = || {
        let mut shell = std::process::Command::new("sh");
        shell.args(["-c", search]).current_dir(&scratch.0);
        stdout(&shell.env("HOME", scratch.home()).output().unwrap())
    };
    let hook = workspace()
        .join(PLUGIN)
        .join("com.github.copilot/hooks/hooks.json");
    for file in [
        scratch.home().join(".copilot/hooks/loft.json"),
        scratch.home().join(".copilot/settings.json"),
        scratch.0.join(".github/hooks/loft.json"),
        scratch.0.join(".github/copilot/settings.json"),
        scratch.0.join(".claude/settings.json"),
    ] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{\"enabledPlugins\": {\"loft@ask-loft\": true}}").unwrap();
        assert_eq!(find(), "", "{}", file.display());
        fs::copy(&hook, &file).unwrap();
        let found = find();
        let name = file.file_name().unwrap().to_str().unwrap();
        assert!(
            found.trim_end().ends_with(name),
            "{}: {found}",
            file.display()
        );
        fs::remove_file(&file).unwrap();
    }
}

#[test]
fn the_guide_tells_a_listed_plugin_from_one_whose_briefing_reached_the_agent() {
    says(&[
        "`copilot plugin list`",
        "That shows only that Copilot found the plugin",
        "ask the agent for its Yard caller",
        "`Yard caller: --host github-copilot`",
        "`loft yard doctor` doesn't check this plugin yet",
        "If the agent has no caller",
    ]);
}

#[test]
fn the_guide_turns_the_plugin_off_updates_it_and_removes_it_with_its_marketplace() {
    let section = section();
    let blocks = shell_blocks(&section);
    for given in [TURN_OFF, REMOVE] {
        assert!(blocks.contains(&given), "{given}: {blocks:?}");
    }
    says(&[
        "`copilot plugin enable loft` turns it on again",
        "Run both: `uninstall` alone only turns the plugin off",
        "shows it as disabled until its marketplace is removed",
        "so does a line in `~/.copilot/settings.json`",
        "`computer-use` and `browser-use` on that list are the client's own",
        "Start a new session afterwards",
        "Neither turning it off nor removing it touches Claude Code's plugin, your other hooks or any Yard Log",
        "To update, bring the checkout and `loft` to the new version together",
    ]);
}

#[test]
fn the_guide_names_the_versions_and_interfaces_the_contracts_ran_and_what_was_not_tried() {
    says(&[CLI_VERSION, CODE_VERSION, RUNTIME_VERSION]);
    says(&[
        "driven through the SDK beside it, not through the window",
        "Not tried:",
        "the Visual Studio Code window",
        "its deprecated Local harness",
        "remote and cloud sessions",
        "the GitHub Copilot app",
        "Windows and Linux",
        "a folder you don't trust",
    ]);
}

#[test]
fn the_guide_states_the_limits_of_context_guards_timeouts_and_check_results() {
    says(&[
        // Context.
        "the agent is told only that Yard is unavailable",
        "GitHub documents `additionalContext` for a start alone",
        // Guards.
        "Only the main agent is guarded",
        "A `PreToolUse` hook that exits with an error blocks the call",
        "the edit isn't judged, and nothing says so",
        // Timeouts.
        "If the hook runs out of time, Copilot goes on to its own permission checks",
        "The plugin sets no time of its own, so each hook has the 30 seconds Copilot gives it",
        // Check results.
        "never as passed or failed",
        "because Copilot reports it as a success",
    ]);
}

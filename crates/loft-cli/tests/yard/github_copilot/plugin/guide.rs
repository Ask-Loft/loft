//! The guide's section on GitHub Copilot: how a person installs the plugin for both local clients,
//! keeps one set of its hooks, checks it, and turns it off or removes it, where the GitHub Copilot app ran
//! it, which versions the contracts ran, and what the hooks cannot do, on Windows above all.

use std::fs;

use serde_json::{Value, json};

use super::{
    CLI_VERSION, CODE_VERSION, DESKTOP_CLI_VERSION, DESKTOP_VERSION, LOCAL, REMOVE,
    RUNTIME_VERSION, SHARED, TURN_OFF, from_checkout, opted_out,
};
use crate::common::skill::disclosure::single_spaced;
use crate::common::skill::markdown::{blocks, shell_blocks};
use crate::common::yard::github_copilot::HOOK;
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
        "Have `loft` on the search path the client gives its hooks, or in `~/.cargo/bin`",
        "On macOS and Linux the hooks need a POSIX `sh`",
        "On Windows every hook of the plugin does nothing",
        "Copilot keeps to its own permissions there",
        "nothing is guarded or recorded, and the agent gets no briefing",
        "The package still holds the two skills, but whether Copilot finds them there wasn't tried",
        "at the version `loft --version` prints",
        "Copilot loads the plugin from that checkout, so keep the folder where it is",
        "The Copilot harness in Visual Studio Code reads the same home",
        "Installing it is your consent to its hooks",
        "First read `hooks.json` and `run-loft.sh` in",
        "asks whether you trust a folder",
        "So trusting such a project can turn the plugin on without your installing it",
        "Loft neither installs the plugin nor answers a trust question for you",
    ]);
}

#[test]
fn the_guide_keeps_one_set_of_hooks_beside_claude_code_s_and_one_set_up_by_hand() {
    says(&[
        "Copilot runs the hooks of every place it reads",
        "If you registered the hook by hand before, remove it",
        "both plugins are named `loft@ask-loft`",
        "Other hooks in `.claude/settings.json` are yours",
        "takes a project's own skill before a plugin's of the same name",
    ]);
}

#[test]
fn the_guide_tells_what_a_project_s_shared_settings_turn_on_and_how_your_own_there_count_first() {
    says(&[
        &format!("Copilot also reads a project's `{SHARED}`"),
        "that file alone can bring Loft's plugin, with nothing installed in your home",
        "The project's entry for the marketplace counts before your own",
        "`loft init` pins it there to a release on GitHub",
        "Without access to GitHub both clients then ran no Loft plugin at all, though it was installed",
        "What they do with GitHub in reach wasn't tried",
        &format!("in the project's `{LOCAL}`"),
        "It changes nothing for anyone else",
        "add these entries to what it holds",
        "Keep it out of your commits",
        "Trust the folder, and start a new session",
    ]);
    // What the contracts give the clients is what the guide gives the person.
    let section = section();
    let settings = blocks(&section, "json").into_iter();
    let settings: Vec<Value> = settings
        .map(|block| serde_json::from_str(block).unwrap())
        .collect();
    assert_eq!(
        settings,
        [from_checkout("/absolute/path/to/loft"), opted_out()]
    );
}

#[test]
fn the_guide_tells_where_the_app_ran_the_plugin_and_where_it_did_not() {
    says(&[
        // What was seen in the app, and what the contracts of its SDK say.
        "local sessions of the standalone Copilot CLI and of the Copilot harness in Visual Studio Code",
        &format!(
            "by hand in the GitHub Copilot app {DESKTOP_VERSION} for macOS, with Copilot CLI {DESKTOP_CLI_VERSION}"
        ),
        "on **This computer**, in the **Current checkout** of a trusted project",
        "both skills, and one briefing with its own caller, branch and revision",
        "The page showed its turn, its tool calls and, in a later try, its tokens",
        "A general chat outside the repository and a session in a new worktree had neither",
        "Nothing else in the app was tried, such as its menus for plugins",
        "other builds of the app may differ",
        "GitHub Desktop is another application",
        // How to try it.
        &format!(
            "the first of the [settings for one project](#keep-one-set-of-copilot-hooks) in its `{LOCAL}`"
        ),
        "an application opened from the Dock",
        "**Open local folder**",
        "**This computer** and **Current checkout**",
        "Whether to trust the folder, if the app asks, is yours to decide",
        "Start a new session after each change to these settings",
        "ask the agent for its Yard caller",
        "Until it gives you one, take it that Yard doesn't run there",
    ]);
}

#[test]
fn the_guide_s_search_names_each_file_that_registers_the_hook_as_this_guide_once_gave_it() {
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
    let by_hand = |command: &str| {
        let entry = json!([{"type": "command", "command": command}]);
        json!({"version": 1, "hooks": { "Stop": entry }}).to_string()
    };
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
        fs::write(&file, by_hand(HOOK)).unwrap();
        let found = find();
        let name = file.file_name().unwrap().to_str().unwrap();
        assert!(
            found.trim_end().ends_with(name),
            "{}: {found}",
            file.display()
        );
        // It reads no command written another way, and the guide doesn't say that it does.
        fs::write(&file, by_hand(&HOOK.replace(' ', "  "))).unwrap();
        assert_eq!(find(), "", "{}", file.display());
        fs::remove_file(&file).unwrap();
    }
    says(&[
        "finds that command only as it is written here",
        "If the agent still gets its briefing twice, look through the hooks in those files yourself",
    ]);
}

#[test]
fn the_guide_tells_a_listed_plugin_from_one_whose_briefing_reached_the_agent() {
    says(&[
        "`copilot plugin list`",
        "That shows only that Copilot found the plugin",
        "ask the agent for its Yard caller",
        "`Yard caller: --host github-copilot`",
        "Where `loft.yard` is `request`, the agent has no caller yet",
        "it was told that Yard Client waits",
        "Send `Use Yard` as a prompt of its own, then ask for the caller",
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
        &format!("Copilot CLI {DESKTOP_CLI_VERSION} as a separate process"),
        &format!("the SDK in the macOS GitHub Copilot app {DESKTOP_VERSION}"),
        "An install made with that same CLI added no second set",
    ]);
    says(&[
        "driven through the SDK beside it, not through the window",
        "Not tried:",
        "the Visual Studio Code window",
        "its deprecated Local harness",
        "remote and cloud sessions",
        "other kinds of session in the GitHub Copilot app",
        "Linux",
        "a folder you don't trust",
        "a marketplace or a pinned release fetched from GitHub",
        "the hooks on Windows",
    ]);
}

#[test]
fn the_guide_tells_the_clients_whose_requests_are_counted_from_those_with_no_counts() {
    says(&[
        "No Copilot hook gives a token count",
        "Copilot CLI, by itself or as the app's SDK starts it, keeps the counts of each model request",
        "`session-store.db` in Copilot's home, which is `COPILOT_HOME` or else `~/.copilot`",
        "The tested runtime of Visual Studio Code keeps no such file, so the page shows no tokens",
        "never a zero in their place",
        "without your prompts, the answers or anything else in that file",
        "changes nothing in it",
        "leaves out the requests of subagents, of earlier turns and from before Yard Client served the \
         session",
        "Another version may keep its counts in another way, and then has none on the page",
    ]);
}

#[test]
fn the_guide_states_the_limits_of_context_guards_timeouts_and_check_results() {
    says(&[
        // Context.
        "the agent is told only that Yard is unavailable",
        "finds no `loft` it can run, one too old to know Copilot, or another program named `loft`",
        "without what Copilot sent, and goes on only if the reply is Loft's",
        "leaves every call to Copilot's own permissions",
        "nothing is guarded or recorded",
        "GitHub documents `additionalContext` for a start alone",
        // Guards.
        "Only the main agent is guarded",
        "A `PreToolUse` hook that exits with an error blocks the call",
        "A `loft` that is missing, can't run or is too old isn't such an error, nor is another program",
        "the edit isn't judged, and nothing says so",
        "This happens in a project that doesn't use Loft too",
        "A subagent's calls aren't blocked for a missing directory",
        "Loft can't tell which turn made it",
        // The end of a session whose directory is gone.
        "the turn stays open and its tasks stay active",
        // Timeouts.
        "If the hook runs out of time, Copilot goes on to its own permission checks",
        "The plugin sets no time of its own, so each hook has the 30 seconds Copilot gives it",
        // Check results.
        "never as passed or failed",
        "because Copilot reports it as a success",
    ]);
}

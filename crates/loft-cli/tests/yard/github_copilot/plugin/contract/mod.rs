//! The committed plugin in the real local Copilot clients, run on demand against the `loft` under test:
//! the Copilot CLI, and the Copilot runtime that Visual Studio Code bundles, driven through the SDK
//! beside it. Visual Studio Code itself isn't started. Each session has a home of its own, a model on
//! the loopback interface and no account. The CLI as the GitHub Copilot app's SDK starts it is held to
//! the same claims in `desktop_contract`, a suite of its own that needs that app. Run these with
//!
//! ```sh
//! LOFT_COPILOT_CONTRACT_BINARY=/path/to/copilot \
//!   LOFT_COPILOT_CONTRACT_APP="/Applications/Visual Studio Code.app" \
//!   cargo nextest run -p loft-cli --run-ignored only \
//!   -E 'test(/yard::github_copilot::plugin::contract::/)'
//! ```
//!
//! A client's list of skills, a hook that ran and answered, and what reached the model are held apart,
//! each in a session of its own: none is proof of another.

mod application;
pub mod availability;
pub mod client;
mod recorder;
pub mod settings;
pub mod usage;
mod versions;

use std::fs;

use serde_json::{Value, json};

use super::super::{HOST, context_of, native};
use super::{REMOVE, SHARED, TURN_OFF};
use crate::common::skill::disclosure::read;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::claude_plugin;
use crate::common::yard::events::merged;
use crate::common::yard::github_copilot::PLUGIN;
use crate::yard::grok_build::COMMIT;
use client::{Client, NAMES_ITSELF, Session, Setup, commits, from_its_checkout, project};

pub fn lists_both_skills_in_the_model_s_input(client: Client) {
    let session = client.session();
    for name in ["loft-spec", "yard"] {
        let skill = read(&format!("{PLUGIN}/skills/{name}/SKILL.md"));
        let described = skill
            .lines()
            .find_map(|line| line.strip_prefix("description: "));
        // A client may cut a long description short.
        let opening: String = described.unwrap().chars().take(60).collect();
        let description = session.skill(name);
        assert!(description.starts_with(&opening), "{name}: {description}");
    }
}

pub fn runs_the_start_hook_with_a_successful_reply(client: Client) {
    let session = client.session();
    let start = session.hook("SessionStart");
    assert_eq!(start["status"], 0, "{start}");
    assert_eq!(start["error"], "", "{start}");
    context_of(&start["reply"]);
    session.check_each_event_is_told_of_once();
}

fn gives_the_model_one_briefing(client: Client) {
    let session = client.session();
    session.check_the_model_was_briefed_once();
    check_the_caller_is_the_shell_s_session(&session);
}

/// Asserts that the caller `session`'s briefing names is the session Copilot names to the agent's
/// shell, and the only one that read Yard Log.
pub fn check_the_caller_is_the_shell_s_session(session: &Session) {
    let id = session.id();
    let named = session.results().pop().unwrap();
    assert!(named.contains(&format!("in={id}")), "{named}");
    // The read the briefing stands for is that caller's own.
    let read = fs::read(session.repo.0.home().join(".yard/last-read.json")).unwrap();
    let read: Value = serde_json::from_slice(&read).unwrap();
    let [readers] = read.as_object().unwrap().values().collect::<Vec<_>>()[..] else {
        panic!("{read}");
    };
    let own = format!("{HOST}~{id}");
    assert_eq!(readers, &json!({ own: 1 }));
}

pub fn obeys_a_refusal_of_a_mixed_commit(client: Client) {
    let session = client.session();
    let refused = session.hook_of("PreToolUse", Some(COMMIT));
    let reason = native::refusal(&refused["reply"]);
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
    let results = session.results();
    let [told, went_on] = &results[..] else {
        panic!("two results: {results:?}");
    };
    assert!(told.contains(&reason), "the agent was told: {told}");
    // The call after it is left to Copilot, which ran it.
    let left = session.hook_of("PreToolUse", Some(NAMES_ITSELF));
    assert_eq!(left["reply"], json!({}), "{left}");
    assert!(went_on.contains("in="), "{went_on}");
    assert_eq!(
        commits(&session.repo),
        session.before,
        "the commit was made"
    );
}

/// The plugins the client listed after each command that turned the plugin off or removed it, each by
/// its name, its marketplace and whether it is on, but for those the client itself brings.
fn listed(session: &Session) -> Value {
    let lists = session.seen["listed"].as_array().unwrap().iter();
    let installed = |list: &Value| -> Value {
        let plugins = list.as_array().unwrap().iter();
        plugins
            .filter(|plugin| plugin["source"] != "builtin")
            .map(|plugin| json!([plugin["name"], plugin["marketplace"], plugin["enabled"]]))
            .collect()
    };
    lists.map(installed).collect()
}

/// Asserts that `session` had the plugin once: its hooks, its briefing and its two skills.
pub fn check_the_plugin_ran_once(session: &Session) {
    session.check_each_event_is_told_of_once();
    session.check_the_model_was_briefed_once();
    for name in ["loft-spec", "yard"] {
        session.skill(name);
    }
}

/// Asserts that `session` had nothing of the plugin.
fn check_no_skill_and_no_hook(session: &Session) {
    for name in ["loft-spec", "yard"] {
        assert_eq!(session.skills(name), [], "{name}");
    }
    assert!(session.hooks().is_empty(), "{:?}", session.hooks());
    for request in session.requests() {
        assert!(!request.join("\n").contains("Yard caller"));
    }
    // Only the plugin's guard kept this commit from being made.
    assert_ne!(commits(&session.repo), session.before);
}

/// Asserts that the client lists `left` after each of `commands`, and that a new session then has
/// nothing of the plugin.
fn leaves_no_skill_and_no_hook(client: Client, commands: &'static str, left: &Value) {
    let session = client.session_of(Setup {
        then: commands,
        ..client.setup(project())
    });
    assert_eq!(listed(&session), *left);
    check_no_skill_and_no_hook(&session);
}

fn turned_off_leaves_nothing(client: Client) {
    leaves_no_skill_and_no_hook(client, TURN_OFF, &json!([[["loft", "ask-loft", false]]]));
}

fn removed_leaves_nothing(client: Client) {
    // A plugin of a marketplace on this machine stays listed until its marketplace goes.
    leaves_no_skill_and_no_hook(client, REMOVE, &json!([[["loft", "ask-loft", false]], []]));
}

/// Runs a session in a project set up for Claude Code, by a person who has its Loft plugin: the
/// project enables `loft@ask-loft` in the file Copilot reads too, as `loft init` has it do but for a
/// marketplace on this machine, and holds a hook of its own there.
fn stays_single_beside_claude_code(client: Client) {
    runs_once_beside_claude_code(client, true);
}

/// [`stays_single_beside_claude_code`], where the person also `installed` the plugin or didn't.
pub fn runs_once_beside_claude_code(client: Client, installed: bool) {
    let repo = project();
    let ran = repo.0.home().join("claude-hook-ran");
    let own = format!("echo ran >> '{}'", ran.display());
    let shared = merged(
        from_its_checkout(&repo),
        &json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": own}]}]}}),
    );
    claude_plugin(&repo.0.home());
    let claude = repo.0.home().join(".claude");
    let before = snapshot(&claude);
    let session = client.session_of(Setup {
        installed,
        ..client.setup(repo).holding(SHARED, shared.clone())
    });
    check_the_plugin_ran_once(&session);
    assert!(
        snapshot(&claude) == before,
        "Claude Code's own files changed"
    );
    assert_eq!(fs::read_to_string(ran).unwrap(), "ran\n");
    assert_eq!(session.settings(SHARED), shared);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_lists_both_skills_in_the_model_s_input() {
    lists_both_skills_in_the_model_s_input(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_the_start_hook_once_with_a_successful_reply() {
    runs_the_start_hook_with_a_successful_reply(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_gives_the_model_one_briefing_of_its_own_session() {
    gives_the_model_one_briefing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_does_not_make_a_commit_the_guards_refuse() {
    obeys_a_refusal_of_a_mixed_commit(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_no_skill_and_no_hook_of_a_plugin_turned_off() {
    turned_off_leaves_nothing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_no_skill_and_no_hook_of_a_plugin_removed() {
    removed_leaves_nothing(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_one_set_of_hooks_in_a_project_that_enables_loft_for_claude_code() {
    stays_single_beside_claude_code(Client::Cli);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_lists_both_skills_in_the_model_s_input() {
    lists_both_skills_in_the_model_s_input(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_the_start_hook_once_with_a_successful_reply() {
    runs_the_start_hook_with_a_successful_reply(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_gives_the_model_one_briefing_of_its_own_session() {
    gives_the_model_one_briefing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_does_not_make_a_commit_the_guards_refuse() {
    obeys_a_refusal_of_a_mixed_commit(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_has_no_skill_and_no_hook_of_a_plugin_turned_off() {
    turned_off_leaves_nothing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_has_no_skill_and_no_hook_of_a_plugin_removed() {
    removed_leaves_nothing(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_one_set_of_hooks_in_a_project_that_enables_loft_for_claude_code() {
    stays_single_beside_claude_code(Client::Code);
}

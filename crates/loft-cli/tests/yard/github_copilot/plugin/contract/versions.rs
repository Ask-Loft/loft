//! Which builds the contracts take, tried without a client: the ones the guide names, and no other whose
//! version only holds the same words.

use serde_json::{Value, json};

use super::super::{
    CLI_VERSION, CODE_VERSION, DESKTOP_CLI_VERSION, DESKTOP_VERSION, RUNTIME_VERSION,
};
use super::client::Client;

/// What the CLI prints after its version.
const UPDATE: &str = "Run 'copilot update' to check for updates.";

/// Each client with what `session.py` reads of the builds it is pinned to, and its CLI's version.
fn pinned() -> [(Client, Value, &'static str); 3] {
    let said = |version| format!("GitHub Copilot CLI {version}.\n{UPDATE}\n");
    let (cli, desktop) = (said(CLI_VERSION), said(DESKTOP_CLI_VERSION));
    [
        (Client::Cli, json!({ "cli": cli }), CLI_VERSION),
        (
            Client::Code,
            json!({"cli": cli, "application": CODE_VERSION, "runtime": RUNTIME_VERSION}),
            CLI_VERSION,
        ),
        (
            Client::Desktop,
            json!({"cli": desktop, "application": DESKTOP_VERSION, "runtime": DESKTOP_CLI_VERSION}),
            DESKTOP_CLI_VERSION,
        ),
    ]
}

#[test]
fn each_client_is_taken_at_the_builds_the_guide_names() {
    for (client, versions, _) in pinned() {
        assert!(client.is_pinned_to(&versions), "{client:?}: {versions}");
    }
}

#[test]
fn a_cli_whose_first_line_is_not_that_very_version_is_another_build() {
    for (client, versions, pin) in pinned() {
        for said in [
            format!("GitHub Copilot CLI {pin}+local.\n{UPDATE}\n"),
            format!("GitHub Copilot CLI {pin}0.\n"),
            format!("GitHub Copilot CLI {pin}..\n"),
            format!("GitHub Copilot CLI {pin}\n"),
            format!("GitHub Copilot CLI {pin}. (local)\n"),
            format!("GitHub Copilot CLI 9.9.9. Update to {pin}.\n"),
            format!("GitHub Copilot CLI 9.9.9.\nGitHub Copilot CLI {pin}.\n"),
            format!("\nGitHub Copilot CLI {pin}.\n"),
            format!("Another CLI {pin}.\n"),
            String::new(),
        ] {
            let mut other = versions.clone();
            other["cli"] = json!(said);
            assert!(!client.is_pinned_to(&other), "{client:?}: {said:?}");
        }
    }
}

#[test]
fn an_application_or_a_runtime_of_another_build_is_not_taken() {
    for (client, versions, _) in pinned() {
        for part in ["application", "runtime"] {
            let Some(pin) = versions[part].as_str() else {
                continue;
            };
            for said in [json!(format!("{pin}+local")), Value::Null] {
                let mut other = versions.clone();
                other[part] = said;
                assert!(!client.is_pinned_to(&other), "{client:?}: {other}");
            }
        }
    }
}

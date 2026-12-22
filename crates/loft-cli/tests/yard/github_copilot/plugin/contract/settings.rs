//! What a trusted project's own settings make of the plugin: the file it shares with Claude Code can
//! bring it by itself, and the person's local Copilot settings leave it out or take it from a checkout.

use serde_json::Value;

use super::super::{LOCAL, SHARED, from_checkout, opted_out};
use super::client::{Client, Setup, checkout, project};
use super::{check_no_skill_and_no_hook, check_the_plugin_ran_once};
use crate::common::{Scratch, stderr};

/// The settings `loft skill install` writes, which pin the marketplace to a release on GitHub.
fn pinned() -> Value {
    let scratch = Scratch::empty();
    let output = scratch.loft(&["skill", "install"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let settings = std::fs::read(scratch.0.join(SHARED)).unwrap();
    let settings: Value = serde_json::from_slice(&settings).unwrap();
    let source = &settings["extraKnownMarketplaces"]["ask-loft"]["source"];
    assert_eq!(source["source"], "github", "{settings}");
    assert!(source["ref"].is_string(), "{settings}");
    settings
}

/// A person's setup in a project, and the settings that take the plugin from their checkout.
fn beside_a_checkout() -> (Setup, Value) {
    let setup = Setup::of(project());
    let from = from_checkout(&checkout(&setup.repo).display().to_string());
    (setup, from)
}

fn comes_with_the_project(client: Client) {
    let (setup, from) = beside_a_checkout();
    let session = client.session_of(Setup {
        installed: false,
        ..setup.holding(SHARED, from)
    });
    check_the_plugin_ran_once(&session);
}

fn stays_out_where_the_person_says_so(client: Client) {
    for installed in [true, false] {
        let (setup, from) = beside_a_checkout();
        let session = client.session_of(Setup {
            installed,
            ..setup.holding(SHARED, from).holding(LOCAL, opted_out())
        });
        check_no_skill_and_no_hook(&session);
        assert_eq!(session.settings(LOCAL), opted_out(), "{installed}");
    }
}

fn comes_from_the_checkout_beside_a_pin(client: Client) {
    let pin = pinned();
    let (setup, from) = beside_a_checkout();
    let setup = setup.holding(SHARED, pin.clone());
    let session = client.session_of(setup.holding(LOCAL, from.clone()));
    check_the_plugin_ran_once(&session);
    assert_eq!(session.settings(SHARED), pin);
    assert_eq!(session.settings(LOCAL), from);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_the_plugin_that_only_a_trusted_project_s_shared_settings_turn_on() {
    comes_with_the_project(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_leaves_out_a_plugin_that_the_person_s_local_settings_turn_off_in_the_project() {
    stays_out_where_the_person_says_so(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_runs_the_checkout_that_local_settings_name_beside_the_project_s_pinned_release() {
    comes_from_the_checkout_beside_a_pin(Client::Cli);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_the_plugin_that_only_a_trusted_project_s_shared_settings_turn_on()
{
    comes_with_the_project(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_leaves_out_a_plugin_that_the_person_s_local_settings_turn_off_in_the_project()
 {
    stays_out_where_the_person_says_so(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_runs_the_checkout_that_local_settings_name_beside_the_project_s_pinned_release()
 {
    comes_from_the_checkout_beside_a_pin(Client::Code);
}

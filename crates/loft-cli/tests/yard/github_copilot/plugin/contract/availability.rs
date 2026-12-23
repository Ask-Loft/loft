//! The plugin where no `loft` serves it, and where Yard Client waits to be asked: in each the agent is
//! told so once, and Copilot goes on with the agent's calls by itself.

use super::super::super::context_of;
use super::client::{Client, Loft, Session, Setup, commits, project};
use crate::common::yard::github_copilot::NOTICE;

/// Asserts that each request held `said` once and no caller, and that no hook held up a call.
fn check_told_once_and_left_alone(session: &Session, said: &str) {
    for request in session.requests() {
        let request = request.join("\n");
        assert_eq!(request.matches(said).count(), 1, "{request}");
        assert!(!request.contains("Yard caller"), "{request}");
    }
    let results = session.results();
    let [_, named] = &results[..] else {
        panic!("two results: {results:?}");
    };
    assert!(named.contains("in="), "{named}");
}

fn goes_on_without(client: Client, loft: Loft) -> Session {
    let session = client.session_of(Setup {
        loft,
        ..client.setup(project())
    });
    check_told_once_and_left_alone(&session, NOTICE);
    assert_ne!(commits(&session.repo), session.before, "a call was blocked");
    session
}

pub fn goes_on_without_a_loft(client: Client) {
    let session = goes_on_without(client, Loft::Missing);
    assert!(session.hooks().is_empty(), "{:?}", session.hooks());
}

fn goes_on_beside_an_old_loft(client: Client) {
    let session = goes_on_without(client, Loft::Old);
    session.check_each_event_is_told_of_once();
    assert!(session.hooks().iter().all(|run| run["status"] == 2));
}

pub fn waits_until_it_is_asked(client: Client) {
    let repo = project();
    repo.git_ok(&["config", "loft.yard", "request"]);
    let session = client.session_of(client.setup(repo));
    let start = session.hook("SessionStart");
    let told = context_of(&start["reply"]);
    assert!(told.starts_with("Yard Client waits"), "{told}");
    check_told_once_and_left_alone(&session, &told);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_goes_on_with_a_notice_where_there_is_no_loft() {
    goes_on_without_a_loft(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_goes_on_with_a_notice_beside_a_loft_from_before_the_provider() {
    goes_on_beside_an_old_loft(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_tells_the_agent_that_yard_waits_where_it_is_kept_on_request() {
    waits_until_it_is_asked(Client::Cli);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_goes_on_with_a_notice_where_there_is_no_loft() {
    goes_on_without_a_loft(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_goes_on_with_a_notice_beside_a_loft_from_before_the_provider() {
    goes_on_beside_an_old_loft(Client::Code);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_tells_the_agent_that_yard_waits_where_it_is_kept_on_request() {
    waits_until_it_is_asked(Client::Code);
}

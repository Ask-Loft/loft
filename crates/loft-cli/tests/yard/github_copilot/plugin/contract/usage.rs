//! The tokens of each model request, which the Copilot CLI keeps in its home for the hooks to find, as an
//! application's SDK starts it too. The runtime in Visual Studio Code keeps none there.

use serde_json::{Value, json};

use super::super::super::HOST;
use super::client::{Client, Session, Setup, project, python_dir};
use crate::common::yard::events::tokens;
use crate::common::yard::grok_build::python;
use crate::common::{Scratch, stderr};
use crate::yard::grok_build::{queued_in, told};

/// A session with the plugin on, whose model says that each request took the tokens `usage`, where it
/// says.
fn session(client: Client, usage: Option<Value>) -> Session {
    client.session_of(Setup {
        usage,
        ..client.setup(project())
    })
}

/// What a model says that counts its tokens: its input, a part of it cached, and its output, of which it
/// reasoned a part.
fn said() -> Value {
    json!({
        "prompt_tokens": 107, "completion_tokens": 19, "total_tokens": 126,
        "prompt_tokens_details": {"cached_tokens": 33},
        "completion_tokens_details": {"reasoning_tokens": 4},
    })
}

/// Whether the client kept a database in its home.
fn keeps_a_store(session: &Session) -> bool {
    let home = session.repo.0.home().join(".copilot");
    home.join("session-store.db").is_file()
}

/// The turn, its calls and its requests, as they wait for the page server the person stopped.
fn activity(session: &Session) -> Vec<Value> {
    let mut events = queued_in(&session.repo.0, HOST, session.id());
    let beside = [json!("guard"), json!("spec.state")];
    events.retain(|event| !beside.contains(&event["kind"]));
    events
}

const WITHOUT_REQUESTS: [&str; 6] = [
    "turn.start",
    "tool.start call_0",
    "tool.end call_0",
    "tool.start call_1",
    "tool.end call_1",
    "turn.end",
];

/// Asserts that each request the model was sent is told of once, before the call it asked for and before
/// the turn ends, with the tokens the model said it took.
pub fn counts_each_request_once(client: Client) {
    let session = session(client, Some(said()));
    assert!(keeps_a_store(&session), "{client:?}");
    let events = activity(&session);
    let whole = [
        "turn.start",
        "request",
        "tool.start call_0",
        "tool.end call_0",
        "request",
        "tool.start call_1",
        "tool.end call_1",
        "request",
        "turn.end",
    ];
    assert_eq!(told(&events), whole, "{client:?}");
    assert_eq!(session.requests().len(), 3, "{client:?}");
    for request in events.iter().filter(|event| event["kind"] == "request") {
        assert_eq!(request["tokens"], tokens(74, 33, 0, 19), "{request}");
        assert_eq!(request["model"], "fixture", "{request}");
        assert_eq!(request["turn"], events[0]["turn"], "{request}");
        assert_eq!(request["session"], session.id(), "{request}");
    }
}

/// Asserts that a request whose tokens the model didn't say is told of with none made up.
pub fn makes_up_no_tokens(client: Client) {
    let session = session(client, None);
    assert!(keeps_a_store(&session), "{client:?}");
    assert_eq!(told(&activity(&session)), WITHOUT_REQUESTS, "{client:?}");
}

/// Prints what the model of `session.py` answers with, as a stream and whole, where it is to say each of
/// two usages: the one it is given, and none.
const ANSWERS: &str = r#"
import json, sys
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[1])
import session
answers = []
for session.Model.usage in (json.loads(sys.argv[2]), None):
    given = {"role": "assistant", "content": "done"}, "stop"
    first = session.chunks(*given).decode().removeprefix("data: ").split("\n")[0]
    answers.append([json.loads(first), json.loads(session.whole(*given))])
print(json.dumps(answers))
"#;

#[test]
fn the_model_says_the_usage_it_is_given_in_a_stream_and_whole_and_else_says_none() {
    let output = python(&Scratch::empty().home())
        .args(["-c", ANSWERS])
        .arg(python_dir())
        .arg(said().to_string())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let answers: [[Value; 2]; 2] = serde_json::from_slice(&output.stdout).unwrap();
    let usages = answers.map(|each| each.map(|answer| answer.get("usage").cloned()));
    let given = || Some(said());
    assert_eq!(usages, [[given(), given()], [None, None]]);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_each_model_request_counted_once_before_the_call_it_asked_for() {
    counts_each_request_once(Client::Cli);
}

#[test]
#[ignore = "requires the Copilot CLI named by LOFT_COPILOT_CONTRACT_BINARY and Python 3; uses a loopback model fixture"]
fn the_real_cli_has_no_tokens_made_up_for_a_model_that_tells_none() {
    makes_up_no_tokens(Client::Cli);
}

#[test]
#[ignore = "requires the Visual Studio Code for macOS named by LOFT_COPILOT_CONTRACT_APP, the Copilot CLI, Node.js and Python 3; uses a loopback model fixture"]
fn the_real_bundled_runtime_keeps_no_counts_and_has_none_made_up() {
    let session = session(Client::Code, Some(said()));
    assert!(!keeps_a_store(&session), "the runtime keeps counts now");
    assert_eq!(told(&activity(&session)), WITHOUT_REQUESTS);
}

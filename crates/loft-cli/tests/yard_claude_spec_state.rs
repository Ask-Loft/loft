//! Whether `spec/` holds a change, as the Claude Yard hook hears it at each `PostToolUse` and
//! posts it to a running page server as a `spec.state` event of the agent the hook names.

use std::fs;

use serde_json::{Value, json};

use crate::served::Served;
use crate::yard::{ASK, Yard};
use crate::yard_claude_hook::{hook, input};
use crate::yard_serve_events::log;

/// A repository holding the Reading List's `spec/`, with Yard Log open and its page server
/// serving it.
fn served() -> (Yard, Served) {
    let yard = Yard::with_spec();
    yard.write("s1", ASK, &["--send"]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// A `PostToolUse` of session `s1`'s main agent, or of the subagent `agent` where one is named.
fn tool_end(yard: &Yard, agent: Option<&str>) -> Value {
    let mut ended = input(yard, "PostToolUse", "s1");
    ended["tool_name"] = json!("Bash");
    if let Some(agent) = agent {
        ended["agent_id"] = json!(agent);
        ended["agent_type"] = json!("reviewer");
    }
    ended
}

/// The `spec.state` events of session `s1`'s event log: whether each says `spec/` changed, and
/// the subagent each names.
fn states(yard: &Yard) -> Vec<(bool, Option<String>)> {
    log(yard, "s1")
        .iter()
        .filter(|event| event["kind"] == "spec.state")
        .map(|event| {
            (
                event["changed"].as_bool().unwrap(),
                event["agent"]["id"].as_str().map(ToOwned::to_owned),
            )
        })
        .collect()
}

fn changed(yard: &mut Yard) {
    yard.git = yard
        .git
        .clone()
        .with(" M", "spec/products/reading-list/product.yaml");
}

fn committed(yard: &mut Yard) {
    yard.rebased();
}

#[test]
fn a_change_of_spec_is_posted_once_each_way_and_nothing_while_it_holds() {
    let (mut yard, _served) = served();
    hook(&yard, &tool_end(&yard, None), None);
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    hook(&yard, &tool_end(&yard, None), None);
    committed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(true, None), (false, None)]);
}

#[test]
fn a_subagent_s_answer_is_its_own_and_its_event_names_it() {
    let (mut yard, _served) = served();
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, Some("a-1")), None);
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(
        states(&yard),
        [(true, Some("a-1".to_owned())), (true, None)]
    );
    let event = log(&yard, "s1")
        .into_iter()
        .find(|event| event["kind"] == "spec.state")
        .unwrap();
    assert_eq!(event["agent"]["type"], "reviewer");
}

#[test]
fn a_change_outside_spec_is_no_change_of_spec() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with(" M", "src/lib.rs");
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), []);
}

#[test]
fn only_a_tool_call_s_end_is_heard_for_spec() {
    let (mut yard, _served) = served();
    changed(&mut yard);
    for event in ["UserPromptSubmit", "Stop"] {
        hook(&yard, &input(&yard, event, "s1"), None);
    }
    assert_eq!(states(&yard), []);
}

#[test]
fn a_tree_with_no_specification_posts_nothing() {
    let (yard, _served) = crate::yard_serve_events::open();
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), []);
}

#[test]
fn the_answers_are_kept_in_the_yard_home_and_forgotten_as_the_session_ends() {
    let (mut yard, _served) = served();
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    let path = yard.scratch.home().join(".yard/claude/spec.json");
    let kept: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept, json!({"s1/main": true}));
    let mut ended = input(&yard, "SessionEnd", "s1");
    ended["reason"] = json!("exit");
    hook(&yard, &ended, None);
    let kept: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept, json!({}));
}

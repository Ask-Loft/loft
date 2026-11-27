//! Whether `spec/` holds a change, as the Codex Yard hook hears it at each `PostToolUse` and
//! queues it as a `spec.state` event of the agent the hook names.

use serde_json::{Value, json};

use crate::yard::Yard;
use crate::yard_codex::{event, hook, state};

/// A `PostToolUse` of the Codex session's main agent, or of the subagent `agent`.
fn tool_end(yard: &Yard, call: &str, agent: Option<&str>) -> Value {
    let mut ended = event(yard, "PostToolUse");
    ended["tool_name"] = json!("Bash");
    ended["tool_use_id"] = json!(call);
    ended["tool_response"] = json!({"exit_code": 0});
    if let Some(agent) = agent {
        ended["agent_id"] = json!(agent);
        ended["agent_type"] = json!("reviewer");
    }
    ended
}

/// The `spec.state` events queued: whether each says `spec/` changed, and the subagent each
/// names.
fn states(yard: &Yard) -> Vec<(bool, Option<String>)> {
    state(yard)["events"]
        .as_array()
        .unwrap()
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
        .with("M ", "spec/products/reading-list/product.yaml");
}

#[test]
fn a_codex_change_of_spec_is_queued_once_each_way_and_nothing_while_it_holds() {
    let mut yard = Yard::with_spec();
    hook(&yard, &tool_end(&yard, "c-1", None));
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, "c-2", None));
    hook(&yard, &tool_end(&yard, "c-3", None));
    yard.rebased();
    hook(&yard, &tool_end(&yard, "c-4", None));
    assert_eq!(states(&yard), [(true, None), (false, None)]);
}

#[test]
fn a_codex_subagent_s_answer_is_its_own_and_its_event_names_it() {
    let mut yard = Yard::with_spec();
    let mut started = event(&yard, "SubagentStart");
    started["agent_id"] = json!("child-one");
    started["agent_type"] = json!("reviewer");
    hook(&yard, &started);
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, "c-1", Some("child-one")));
    assert_eq!(states(&yard), [(true, Some("child-one".to_owned()))]);
}

#[test]
fn a_codex_tool_call_s_start_says_nothing_of_spec() {
    let mut yard = Yard::with_spec();
    changed(&mut yard);
    let mut started = tool_end(&yard, "c-1", None);
    started["hook_event_name"] = json!("PreToolUse");
    hook(&yard, &started);
    assert_eq!(states(&yard), []);
}

#[test]
fn a_codex_tree_with_no_specification_queues_no_answer() {
    let yard = Yard::new();
    hook(&yard, &tool_end(&yard, "c-1", None));
    assert_eq!(states(&yard), []);
}

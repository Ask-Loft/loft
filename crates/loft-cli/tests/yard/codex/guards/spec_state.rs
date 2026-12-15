//! Whether `spec/` holds a change, as the Codex Yard hook hears it at each `PostToolUse` and
//! queues it as a `spec.state` event of the agent the hook names.

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::yard::codex::{event, hook, plan_update, state};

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
fn a_codex_first_answer_and_each_change_of_spec_are_queued_once_and_nothing_while_it_holds() {
    let mut yard = Yard::with_spec();
    hook(&yard, &tool_end(&yard, "c-1", None));
    hook(&yard, &tool_end(&yard, "c-1b", None));
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, "c-2", None));
    hook(&yard, &tool_end(&yard, "c-3", None));
    yard.rebased();
    hook(&yard, &tool_end(&yard, "c-4", None));
    assert_eq!(states(&yard), [(false, None), (true, None), (false, None)]);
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
    let mut yard = Yard::new();
    // A repository that turns Yard Client on, though its tree holds no specification.
    yard.git = yard.git.clone().with_config("loft.yard", "true");
    hook(&yard, &tool_end(&yard, "c-1", None));
    assert_eq!(states(&yard), []);
}

#[test]
fn a_codex_update_plan_moves_no_agent() {
    let yard = Yard::with_spec();
    let mut updated = plan_update(
        event(&yard, "PostToolUse"),
        &[("Write the code", "in_progress")],
    );
    updated["tool_use_id"] = json!("c-1");
    hook(&yard, &updated);
    let kinds: Vec<String> = state(&yard)["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect();
    assert!(
        kinds
            .iter()
            .all(|kind| !matches!(kind.as_str(), "plan.start" | "plan.sent" | "plan.end")),
        "{kinds:?}"
    );
}

#[test]
fn a_codex_edit_under_spec_that_leaves_it_clean_queues_a_clean_answer() {
    let yard = Yard::with_spec();
    let mut started = event(&yard, "PreToolUse");
    started["tool_name"] = json!("apply_patch");
    started["tool_use_id"] = json!("c-1");
    started["tool_input"] = json!(
        "*** Begin Patch\n*** Update File: spec/products/reading-list/product.yaml\n@@\n-a\n+a\n*** End Patch\n"
    );
    hook(&yard, &started);
    hook(&yard, &tool_end(&yard, "c-1", None));
    assert_eq!(states(&yard), [(false, None)]);
}

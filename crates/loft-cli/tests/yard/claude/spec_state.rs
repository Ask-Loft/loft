//! Whether `spec/` holds a change, as the Claude Yard hook hears it at each tool call's end and
//! posts it to a running page server as a `spec.state` event of the agent the hook names.

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::claude::{hook, input};
use crate::common::yard::events::log;
use crate::common::yard::{ASK, Yard};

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

#[test]
fn the_first_answer_and_each_change_of_spec_are_posted_once_and_nothing_while_it_holds() {
    let (mut yard, _served) = served();
    hook(&yard, &tool_end(&yard, None), None);
    hook(&yard, &tool_end(&yard, None), None);
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    hook(&yard, &tool_end(&yard, None), None);
    yard.rebased();
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(false, None), (true, None), (false, None)]);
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
fn a_tool_call_that_ends_failed_posts_its_answer_too() {
    let (mut yard, _served) = served();
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    yard.rebased();
    let mut failed = tool_end(&yard, None);
    failed["hook_event_name"] = json!("PostToolUseFailure");
    hook(&yard, &failed, None);
    assert_eq!(states(&yard), [(true, None), (false, None)]);
}

#[test]
fn a_change_outside_spec_is_no_change_of_spec() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with(" M", "src/lib.rs");
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(false, None)]);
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
    let (yard, _served) = crate::common::yard::events::open();
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), []);
}

#[test]
fn the_answers_are_kept_in_the_yard_home_and_forgotten_as_the_session_ends() {
    let (mut yard, _served) = served();
    changed(&mut yard);
    hook(&yard, &tool_end(&yard, None), None);
    let kept = "claude/activity/s1.json";
    assert_eq!(yard.home_file(kept)["spec"], json!({"main": true}));
    yard.rebased();
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(yard.home_file(kept)["spec"], json!({"main": false}));
    let mut ended = input(&yard, "SessionEnd", "s1");
    ended["reason"] = json!("exit");
    hook(&yard, &ended, None);
    assert!(!yard.scratch.home().join(".yard").join(kept).exists());
}

#[test]
fn an_edit_under_spec_that_leaves_it_clean_posts_a_clean_answer() {
    let (yard, _served) = served();
    let mut ended = tool_end(&yard, None);
    ended["tool_name"] = json!("Edit");
    let file = yard
        .scratch
        .0
        .join("spec/products/reading-list/product.yaml");
    ended["tool_input"] = json!({"file_path": file.display().to_string()});
    hook(&yard, &ended, None);
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(false, None)]);
}

#[test]
fn an_edit_under_spec_that_leaves_it_as_clean_as_it_was_posts_a_clean_answer_once_more() {
    let (yard, _served) = served();
    hook(&yard, &tool_end(&yard, None), None);
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(false, None)]);
    let mut edit = tool_end(&yard, None);
    edit["tool_name"] = json!("Edit");
    edit["tool_use_id"] = json!("c1");
    edit["tool_input"] = json!({"file_path": "spec/products/reading-list/product.yaml"});
    for event in ["PreToolUse", "PostToolUse"] {
        edit["hook_event_name"] = json!(event);
        hook(&yard, &edit, None);
    }
    hook(&yard, &tool_end(&yard, None), None);
    assert_eq!(states(&yard), [(false, None), (false, None)]);
}

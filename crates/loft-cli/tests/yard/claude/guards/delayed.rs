//! The guards where the hooks hear an edit before the Loft mod's events of it reach the page
//! server, which the mod posts in the background, and where the hooks cannot keep what they
//! heard: the next call is judged by every edit made before it, whenever its events arrive.

use std::fs;

use serde_json::{Value, json};

use super::{AT, at_level, editing, in_spec};
use crate::common::yard::Yard;
use crate::common::yard::claude::{PRODUCT, denied, guards, hook, input, served};
use crate::common::yard::events::{dir, log};

/// Makes an edit under `spec/` as call `call`, where Claude Code names one, of session `s1`'s
/// main agent: its `PreToolUse`, the change git then sees, and its end, `PostToolUse`.
fn finish_spec_edit(yard: &mut Yard, call: Option<&str>) {
    let start = spec_edit(yard, call);
    assert_eq!(denied(&hook(yard, &start, None)), None);
    changed(yard);
    ended(yard, &start, "PostToolUse");
}

/// The `PreToolUse` of an edit under `spec/`.
fn spec_edit(yard: &Yard, call: Option<&str>) -> Value {
    let mut edit = editing(yard, PRODUCT);
    edit["tool_input"]["file_path"] = json!(format!("{}/{PRODUCT}", dir(yard)));
    if let Some(call) = call {
        edit["tool_use_id"] = json!(call);
    }
    edit
}

/// Runs the hook of `event` that ends the call `start` began.
fn ended(yard: &Yard, start: &Value, event: &str) {
    let mut end = start.clone();
    end["hook_event_name"] = json!(event);
    hook(yard, &end, None);
}

/// Leaves a change under `spec/` that git sees.
fn changed(yard: &mut Yard) {
    yard.git = yard.git.clone().with(" M", PRODUCT);
}

/// Ends a shell call, at which the hook asks git about `spec/`.
fn shell_ends(yard: &Yard) {
    let mut end = input(yard, "PostToolUse", "s1");
    end["tool_name"] = json!("Bash");
    hook(yard, &end, None);
}

/// Delivers the mod's events of the edit `call`, which `failed` or not.
fn delivered(yard: &Yard, call: Option<&str>, failed: bool) {
    let mut start = json!({"id": format!("{call:?}-start"), "session": "s1", "at": AT,
        "dir": dir(yard), "kind": "tool.start", "tool": "Edit",
        "input": {"file_path": format!("{}/{PRODUCT}", dir(yard))}});
    let mut end = json!({"id": format!("{call:?}-end"), "session": "s1", "at": AT,
        "dir": dir(yard), "kind": "tool.end", "tool": "Edit", "failed": failed});
    if let Some(call) = call {
        start["call"] = json!(call);
        end["call"] = json!(call);
    }
    let batch = json!({"version": 1, "observations": [start, end]});
    let sent = yard.run_with(&["claude", "hook", "--observations"], &batch.to_string());
    assert!(sent.status.success(), "{}", crate::common::stderr(&sent));
}

/// Leaves the stage `build` for another, as its main agent writes Yard Log.
fn next_stage(yard: &Yard) -> Value {
    let stages = json!([
        {"id": "build", "kind": "stage", "title": "Build", "status": "done"},
        {"id": "next", "kind": "stage", "title": "Next", "status": "active"}
    ]);
    yard.write("s1", &stages.to_string(), &[])
}

/// Whether the main agent's next edit of code is denied as one made in `spec`.
fn code_denied(yard: &Yard) -> bool {
    let reply = hook(yard, &editing(yard, "src/lib.rs"), None);
    denied(&reply).is_some_and(|reason| reason.contains("code-in-spec"))
}

/// Puts a file where the hook's folder of activities goes, so that it can keep none.
fn blocked(yard: &Yard) {
    let home = yard.scratch.home().join(".yard/claude");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("activity"), "blocked").unwrap();
}

#[test]
fn an_edit_is_denied_even_when_the_activity_folder_is_blocked() {
    let (mut yard, served) = served();
    in_spec(&mut yard, &served);
    blocked(&yard);
    let reply = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert!(denied(&reply).is_some(), "{reply}");
    assert_eq!(
        guards(&yard),
        [("code-in-spec".to_owned(), "refused".to_owned())]
    );
}

#[test]
fn a_turn_s_end_is_judged_and_a_compaction_told_where_no_activity_can_be_kept() {
    let (mut yard, served) = served();
    in_spec(&mut yard, &served);
    blocked(&yard);
    // What an earlier `loft` kept cannot be carried on either.
    let modes = yard.scratch.home().join(".yard/claude/modes.json");
    fs::write(&modes, r#"{"s1":true}"#).unwrap();
    let kept = hook(&yard, &input(&yard, "Stop", "s1"), None);
    assert_eq!(kept["hookOutput"]["decision"], "block", "{kept}");
    hook(&yard, &input(&yard, "PostCompact", "s1"), None);
    // The answer for `spec/` is left to a hook that can keep it, so that it is told once.
    shell_ends(&yard);
    let told: Vec<Value> = log(&yard, "s1")
        .iter()
        .skip(1)
        .map(|event| event["kind"].clone())
        .collect();
    assert_eq!(told, ["guard", "compaction"]);
    assert_eq!(fs::read_to_string(modes).unwrap(), r#"{"s1":true}"#);
}

#[test]
fn a_delayed_mod_post_does_not_let_a_code_edit_follow_a_spec_edit() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    assert!(code_denied(&yard));
    let starts = |yard: &Yard| {
        let events = log(yard, "s1");
        let starts = events.iter().filter(|event| event["kind"] == "tool.start");
        starts.count()
    };
    assert_eq!(starts(&yard), 0, "the mod posts the edit");
    delivered(&yard, Some("e1"), false);
    assert!(code_denied(&yard));
    assert_eq!(starts(&yard), 1);
}

#[test]
fn a_write_that_makes_a_stage_active_is_refused_after_a_spec_edit_the_mod_has_yet_to_post() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    assert_eq!(next_stage(&yard)["outcome"], "refused");
}

#[test]
fn a_spec_edit_without_a_call_id_still_protects_the_next_edit_after_delivery() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, None);
    delivered(&yard, None, false);
    assert!(code_denied(&yard));
    let events = log(&yard, "s1");
    let starts: Vec<&Value> = events
        .iter()
        .filter(|event| event["kind"] == "tool.start")
        .collect();
    assert_eq!(starts.len(), 1, "{events:?}");
    assert_eq!(starts[0]["edits"], json!(["spec"]));
    assert!(starts[0].get("call").is_none(), "{}", starts[0]);
}

#[test]
fn a_failed_spec_edit_moves_its_agent_nowhere_whoever_changed_spec_and_however_it_is_named() {
    for call in [Some("e1"), None] {
        let (mut yard, _served) = served();
        let start = spec_edit(&yard, call);
        hook(&yard, &start, None);
        changed(&mut yard);
        ended(&yard, &start, "PostToolUseFailure");
        assert!(!code_denied(&yard), "{call:?}");
        delivered(&yard, call, true);
        assert!(!code_denied(&yard), "{call:?}");
    }
}

#[test]
fn a_spec_edit_the_person_denies_moves_its_agent_nowhere_once_the_mod_tells_of_it() {
    let (mut yard, _served) = served();
    // Claude Code runs no hook as the call ends.
    hook(&yard, &spec_edit(&yard, Some("e1")), None);
    changed(&mut yard);
    delivered(&yard, Some("e1"), true);
    assert!(!code_denied(&yard));
}

#[test]
fn a_spec_edit_told_of_after_spec_was_clean_again_does_not_return_its_agent_to_spec() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    yard.rebased();
    shell_ends(&yard);
    // Another agent changes `spec/`, and then the mod's events of the first edit arrive.
    changed(&mut yard);
    assert!(!code_denied(&yard));
    delivered(&yard, Some("e1"), false);
    assert!(!code_denied(&yard));
    finish_spec_edit(&mut yard, Some("e2"));
    assert!(code_denied(&yard), "a later edit counts again");
}

#[test]
fn a_spec_edit_told_of_after_its_gate_was_passed_does_not_return_its_agent_to_spec() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    at_level(&mut yard, "record");
    assert_eq!(next_stage(&yard)["outcome"], "written");
    at_level(&mut yard, "enforce");
    assert!(!code_denied(&yard));
    delivered(&yard, Some("e1"), false);
    assert!(!code_denied(&yard));
}

#[test]
fn of_spec_edits_made_at_once_the_one_that_is_made_holds_its_agent_in_spec() {
    let (mut yard, _served) = served();
    let [one, two] = ["e1", "e2"].map(|call| spec_edit(&yard, Some(call)));
    hook(&yard, &one, None);
    hook(&yard, &two, None);
    // A call that ends meanwhile finds `spec/` clean still.
    shell_ends(&yard);
    changed(&mut yard);
    ended(&yard, &two, "PostToolUse");
    ended(&yard, &one, "PostToolUseFailure");
    assert!(code_denied(&yard));
}

#[test]
fn a_spec_edit_the_mod_has_yet_to_post_holds_no_other_agent() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    let mut other = editing(&yard, "src/lib.rs");
    other["agent_id"] = json!("a-1");
    other["agent_type"] = json!("Explore");
    assert_eq!(denied(&hook(&yard, &other, None)), None);
    let mut elsewhere = editing(&yard, "src/lib.rs");
    elsewhere["session_id"] = json!("s2");
    assert_eq!(denied(&hook(&yard, &elsewhere, None)), None);
}

#[test]
fn a_named_edit_under_spec_still_posts_the_first_dirty_answer() {
    let (mut yard, _served) = served();
    finish_spec_edit(&mut yard, Some("e1"));
    let states = |yard: &Yard| -> Vec<Value> {
        let events = log(yard, "s1").into_iter();
        let states = events.filter(|event| event["kind"] == "spec.state");
        states.map(|event| event["changed"].clone()).collect()
    };
    assert_eq!(states(&yard), [json!(true)]);
    finish_spec_edit(&mut yard, Some("e2"));
    assert_eq!(states(&yard), [json!(true)], "the answer is the same");
    yard.rebased();
    shell_ends(&yard);
    shell_ends(&yard);
    assert_eq!(states(&yard), [json!(true), json!(false)]);
}

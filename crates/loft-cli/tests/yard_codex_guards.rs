//! The guards in the Codex Yard hook: before a tool call that patches files, and as a main
//! agent's turn would end, through the shipped binary with simulated git and a running page
//! server that keeps the session's event log.

use serde_json::{Value, json};

use crate::served::Served;
use crate::yard::Yard;
use crate::yard_codex::{event, hook, state};
use crate::yard_serve_events::{dir, post};

/// A repository holding the Reading List's `spec/`, with Yard Log open on an active stage and
/// its page server serving it.
fn served() -> (Yard, Served) {
    let yard = Yard::with_spec();
    let stage = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;
    yard.write("s1", stage, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// Moves the Codex session's main agent to `spec`, by a patch under `spec/` its page server
/// hears, which leaves a change under `spec/` that git sees.
fn in_spec(yard: &mut Yard, served: &Served) {
    yard.git = yard
        .git
        .clone()
        .with("M ", crate::yard_claude_guards::PRODUCT);
    let patch = json!({"host": "codex", "session": "codex-session", "dir": dir(yard),
        "at": "2026-01-01T00:00:00Z", "kind": "tool.start", "tool": "apply_patch", "call": "c0",
        "edits": ["spec"]});
    post(served, &[patch]);
}

/// A `PreToolUse` of the Codex session's main agent that patches `paths`.
fn patching(yard: &Yard, paths: &[&str]) -> Value {
    let files: Vec<String> = paths
        .iter()
        .map(|path| format!("*** Update File: {path}\n@@\n-a\n+b\n"))
        .collect();
    let patch = format!("*** Begin Patch\n{}*** End Patch\n", files.concat());
    let mut start = event(yard, "PreToolUse");
    start["tool_name"] = json!("apply_patch");
    start["tool_use_id"] = json!("c-1");
    start["tool_input"] = json!(patch);
    start
}

/// The reason the hook's document denies its tool call with, where it denies it.
fn denied(document: &Value) -> Option<&str> {
    let specific = &document["hookOutput"]["hookSpecificOutput"];
    (specific["permissionDecision"] == "deny")
        .then(|| specific["permissionDecisionReason"].as_str())?
}

/// The rules of the `guard` events the Codex session queued.
fn guards(yard: &Yard) -> Vec<String> {
    state(yard)["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["kind"] == "guard")
        .map(|event| event["rule"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_codex_patch_of_spec_and_other_files_is_denied_through_its_native_hook() {
    let (yard, _served) = served();
    let output = hook(
        &yard,
        &patching(
            &yard,
            &["spec/products/reading-list/product.yaml", "src/lib.rs"],
        ),
    );
    let reason = denied(&output).expect("the patch is denied");
    assert!(reason.contains("spec-and-code-in-one-edit"), "{reason}");
    assert_eq!(guards(&yard), ["spec-and-code-in-one-edit"]);
}

#[test]
fn a_refused_codex_patch_ends_failed_and_leaves_its_agent_in_build() {
    let (yard, served) = served();
    let both = ["spec/products/reading-list/product.yaml", "src/lib.rs"];
    let refused = hook(&yard, &patching(&yard, &both));
    assert!(denied(&refused).is_some(), "{refused}");
    let queued = state(&yard)["events"].as_array().unwrap().clone();
    let ends: Vec<&Value> = queued
        .iter()
        .filter(|event| event["kind"] == "tool.end")
        .collect();
    assert_eq!(ends.len(), 1, "{queued:?}");
    assert_eq!(ends[0]["call"], "c-1");
    assert_eq!(ends[0]["failed"], true);
    post(&served, &queued);
    let code = hook(&yard, &patching(&yard, &["src/lib.rs"]));
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_codex_patch_of_spec_alone_goes_through_and_one_of_code_is_denied_in_spec() {
    let (mut yard, served) = served();
    in_spec(&mut yard, &served);
    let spec = hook(
        &yard,
        &patching(&yard, &["spec/products/reading-list/product.yaml"]),
    );
    assert!(denied(&spec).is_none(), "{spec}");
    let code = hook(&yard, &patching(&yard, &["src/lib.rs"]));
    assert!(
        denied(&code).is_some_and(|reason| reason.contains("code-in-spec")),
        "{code}"
    );
}

#[test]
fn a_codex_main_agent_s_turn_in_spec_is_kept_going_once_in_each_turn() {
    let (mut yard, served) = served();
    in_spec(&mut yard, &served);
    let stop = event(&yard, "Stop");
    let kept = hook(&yard, &stop)["hookOutput"].clone();
    assert_eq!(kept["decision"], "block", "{kept}");
    let reason = kept["reason"].as_str().unwrap();
    assert!(reason.contains("turn-end-in-spec"), "{reason}");
    assert_eq!(hook(&yard, &stop)["hookOutput"], json!({}));
    let mut next = stop;
    next["turn_id"] = json!("turn-two");
    assert_eq!(hook(&yard, &next)["hookOutput"]["decision"], "block");
}

#[test]
fn a_codex_session_starts_with_an_unknown_level_of_the_guards_named_in_its_context() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with_config("loft.guards", "strict");
    let output = hook(&yard, &event(&yard, "SessionStart"));
    let context = output["hookOutput"]["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default();
    assert!(context.contains("`loft.guards` is `strict`"), "{output}");
}

#[test]
fn a_commit_a_codex_shell_call_made_that_holds_spec_and_code_is_recorded_once_made() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().committed("c0", &["README.md"]);
    let mut start = event(&yard, "PreToolUse");
    start["tool_name"] = json!("Bash");
    start["tool_use_id"] = json!("c-2");
    start["tool_input"] = json!({"command": "sh scripts/save.sh"});
    assert_eq!(hook(&yard, &start)["hookOutput"], json!({}));
    assert_eq!(state(&yard)["heads"][0][0], "c-2", "the call is watched");
    yard.git = yard.git.clone().committed(
        "c1",
        &["spec/products/reading-list/product.yaml", "src/lib.rs"],
    );
    let mut end = start;
    end["hook_event_name"] = json!("PostToolUse");
    hook(&yard, &end);
    assert_eq!(guards(&yard), ["spec-and-code-in-one-commit"]);
    let queued = state(&yard);
    let guard = queued["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["kind"] == "guard")
        .unwrap();
    assert_eq!(guard["response"], "recorded");
    assert_eq!(queued["heads"], json!([]), "the call is forgotten");
}

#[test]
fn at_warn_a_codex_turn_in_spec_ends_with_the_host_s_message_and_the_next_prompt_hands_it_to_the_model()
 {
    let (mut yard, served) = served();
    in_spec(&mut yard, &served);
    yard.git = yard.git.clone().with_config("loft.guards", "warn");
    let ended = hook(&yard, &event(&yard, "Stop"))["hookOutput"].clone();
    // The properties of Codex's `stop.command.output` schema, which admits no other.
    let allowed = [
        "continue",
        "decision",
        "reason",
        "stopReason",
        "suppressOutput",
        "systemMessage",
    ];
    let fields = ended.as_object().expect("an output object");
    assert!(
        fields.keys().all(|key| allowed.contains(&key.as_str())),
        "{ended}"
    );
    assert_ne!(ended["decision"], "block", "{ended}");
    let message = ended["systemMessage"].as_str().unwrap_or_default();
    assert!(message.contains("turn-end-in-spec"), "{ended}");
    let context = |output: &Value| {
        output["hookOutput"]["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    let prompted = hook(&yard, &event(&yard, "UserPromptSubmit"));
    assert!(
        context(&prompted).contains("turn-end-in-spec"),
        "{prompted}"
    );
    let again = hook(&yard, &event(&yard, "UserPromptSubmit"));
    assert!(!context(&again).contains("turn-end-in-spec"), "{again}");
}

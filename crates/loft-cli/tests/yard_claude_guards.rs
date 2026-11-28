//! The guards in the Claude Yard hook: before a tool call that edits a file or runs `git
//! commit`, and as a main agent's turn would end, through the shipped binary with simulated git
//! and a running page server that keeps the session's event log.

use serde_json::{Value, json};

use crate::served::Served;
use crate::yard::Yard;
use crate::yard_claude_hook::{context, hook, input};
use crate::yard_serve_events::{dir, log, post};
use crate::yard_serve_page_data::log_of;

const AT: &str = "2026-01-01T00:00:00Z";

/// A repository holding the Reading List's `spec/`, with Yard Log open on an active stage and
/// its page server serving it.
fn served() -> (Yard, Served) {
    let yard = Yard::with_spec();
    let stage = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "active"}]"#;
    yard.write("s1", stage, &[]);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    (yard, served)
}

/// Moves session `s1`'s main agent to `spec`, by an edit under `spec/` its page server hears.
fn in_spec(yard: &Yard, served: &Served) {
    let edit = json!({"session": "s1", "dir": dir(yard), "at": AT, "kind": "tool.start",
        "tool": "Edit", "call": "e0", "spec": true});
    post(served, &[edit]);
}

/// Moves session `s1`'s main agent to `plan`, by the host's plan mode its page server hears.
fn in_plan(yard: &Yard, served: &Served) {
    let planning = json!({"session": "s1", "dir": dir(yard), "at": AT, "kind": "plan.start"});
    post(served, &[planning]);
}

/// A `PreToolUse` of session `s1`'s main agent that edits `path`, from the tree's top.
fn editing(yard: &Yard, path: &str) -> Value {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Edit");
    start["tool_input"] = json!({"file_path": yard.scratch.0.join(path).display().to_string()});
    start
}

/// A `PreToolUse` of session `s1`'s main agent that runs `command`.
fn running(yard: &Yard, command: &str) -> Value {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Bash");
    start["tool_input"] = json!({"command": command});
    start
}

/// The reason a hook's document denies its tool call with, where it denies it.
fn denied(document: &Value) -> Option<&str> {
    let output = &document["hookOutput"]["hookSpecificOutput"];
    (output["permissionDecision"] == "deny").then(|| output["permissionDecisionReason"].as_str())?
}

/// The `guard` events of session `s1`'s event log: each one's rule and response.
fn guards(yard: &Yard) -> Vec<(String, String)> {
    log(yard, "s1")
        .iter()
        .filter(|event| event["kind"] == "guard")
        .map(|event| {
            (
                event["rule"].as_str().unwrap().to_owned(),
                event["response"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn at_level(yard: &mut Yard, level: &str) {
    yard.git = yard.git.clone().with_config("loft.guards", level);
}

#[test]
fn an_edit_outside_spec_is_denied_in_spec_naming_the_gate_and_kept_as_a_guard_event() {
    let (yard, served) = served();
    in_spec(&yard, &served);
    let document = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    let reason = denied(&document).expect("the edit is denied");
    assert!(reason.contains("`code-in-spec` (mode `spec`)"), "{reason}");
    assert!(reason.contains("Next: 1."), "{reason}");
    assert_eq!(
        guards(&yard),
        [("code-in-spec".to_owned(), "refused".to_owned())]
    );
    let event = log(&yard, "s1")
        .into_iter()
        .find(|event| event["kind"] == "guard")
        .unwrap();
    assert!(event.get("agent").is_none(), "{event}");
}

#[test]
fn an_edit_under_spec_whose_call_fails_leaves_its_agent_in_build() {
    let (yard, served) = served();
    let start = json!({"session": "s1", "dir": dir(&yard), "at": AT, "kind": "tool.start",
        "tool": "Edit", "call": "e1", "spec": true});
    let end = json!({"session": "s1", "dir": dir(&yard), "at": AT, "kind": "tool.end",
        "tool": "Edit", "call": "e1", "failed": true});
    post(&served, &[start, end]);
    let code = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert!(denied(&code).is_none(), "{code}");
}

#[test]
fn a_refusal_in_spec_names_the_checks_only_while_they_fail() {
    let (yard, served) = served();
    in_spec(&yard, &served);
    let reason = denied(&hook(&yard, &editing(&yard, "src/lib.rs"), None))
        .expect("the edit is denied")
        .to_owned();
    assert!(
        reason.contains("Next: 1. Record a `spec-change` view"),
        "{reason}"
    );
    let path = yard.scratch.0.join(PRODUCT);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{text}\n\n")).unwrap();
    let reason = denied(&hook(&yard, &editing(&yard, "src/lib.rs"), None))
        .expect("the edit is denied")
        .to_owned();
    assert!(
        reason.contains("Next: 1. Make `loft fmt --check`"),
        "{reason}"
    );
}

#[test]
fn a_refusal_reaches_the_page_in_its_session_s_activity_with_its_rule_and_its_stage() {
    let (yard, served) = served();
    in_spec(&yard, &served);
    assert!(denied(&hook(&yard, &editing(&yard, "src/lib.rs"), None)).is_some());
    let read = log_of(&yard, &served, "feature");
    let guards = &read["activity"][0]["guards"];
    assert_eq!(guards.as_array().map(Vec::len), Some(1), "{read}");
    assert_eq!(guards[0]["rule"], "code-in-spec");
    assert_eq!(guards[0]["response"], "refused");
    assert_eq!(guards[0]["stage"], read["stages"][0]["key"], "{read}");
    assert!(guards[0].get("agent").is_none(), "{guards}");
}

#[test]
fn an_edit_under_spec_of_the_trace_file_or_outside_the_tree_goes_through_in_spec() {
    let (yard, served) = served();
    in_spec(&yard, &served);
    for path in ["spec/products/reading-list/product.yaml", "loft.trace.yaml"] {
        let document = hook(&yard, &editing(&yard, path), None);
        assert_eq!(document["hookOutput"], json!({}), "{path}");
    }
    let mut outside = editing(&yard, "x");
    outside["tool_input"]["file_path"] = json!("/tmp/elsewhere/notes.txt");
    assert_eq!(hook(&yard, &outside, None)["hookOutput"], json!({}));
    assert_eq!(guards(&yard), []);
}

#[test]
fn at_warn_a_hard_breach_goes_through_and_the_agent_is_told_and_at_record_it_is_only_kept() {
    let (mut yard, served) = served();
    in_spec(&yard, &served);
    at_level(&mut yard, "warn");
    let told = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert!(denied(&told).is_none());
    assert!(
        context(&told).is_some_and(|text| text.contains("code-in-spec")),
        "{told}"
    );
    at_level(&mut yard, "record");
    let recorded = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert_eq!(recorded["hookOutput"], json!({}));
    assert_eq!(
        guards(&yard),
        [
            ("code-in-spec".to_owned(), "told".to_owned()),
            ("code-in-spec".to_owned(), "recorded".to_owned())
        ]
    );
}

#[test]
fn an_unknown_level_acts_as_enforce_and_is_named_as_the_session_starts() {
    let (mut yard, served) = served();
    in_spec(&yard, &served);
    at_level(&mut yard, "strict");
    assert!(denied(&hook(&yard, &editing(&yard, "src/lib.rs"), None)).is_some());
    let mut start = input(&yard, "SessionStart", "s1");
    start["source"] = json!("startup");
    let started = hook(&yard, &start, None);
    assert!(
        context(&started).is_some_and(|text| text.contains("`loft.guards` is `strict`")),
        "{started}"
    );
}

#[test]
fn a_commit_of_spec_and_other_files_is_denied_naming_the_spec_files_to_commit_alone() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml")
        .with("M ", "src/lib.rs");
    let reason = denied(&hook(
        &yard,
        &running(&yard, "git add -A && git commit -m x"),
        None,
    ))
    .expect("the commit is denied")
    .to_owned();
    assert!(reason.contains("spec-and-code-in-one-commit"), "{reason}");
    assert!(
        reason.contains("spec/products/reading-list/product.yaml alone"),
        "{reason}"
    );
}

#[test]
fn a_commit_with_all_counts_the_tracked_changes_it_would_stage() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml")
        .with(" M", "src/lib.rs");
    assert!(
        denied(&hook(&yard, &running(&yard, "git commit -m x"), None))
            .is_none_or(|reason| !reason.contains("one-commit"))
    );
    let all = hook(&yard, &running(&yard, "git commit -am x"), None);
    assert!(
        denied(&all).is_some_and(|reason| reason.contains("spec-and-code-in-one-commit")),
        "{all}"
    );
}

#[test]
fn a_commit_of_spec_alone_is_denied_until_a_view_at_the_state_root_is_approved() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let commit = running(&yard, "git commit -m spec");
    let before = denied(&hook(&yard, &commit, None)).map(ToOwned::to_owned);
    assert!(
        before
            .as_deref()
            .is_some_and(|reason| reason.contains("spec-commit-before-gate")),
        "{before:?}"
    );
    let gate = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "x"}]"#;
    yard.write("s1", gate, &["--send"]);
    assert!(
        denied(&hook(&yard, &commit, None)).is_some(),
        "an open approval lets no commit through"
    );
    yard.answer("s1", r#"[{"block": "a1", "verdict": "approved"}]"#);
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

const PRODUCT: &str = "spec/products/reading-list/product.yaml";

/// Sends approval `id` in stage `stage`, which the person approves.
fn approved(yard: &Yard, stage: &str, id: &str) {
    let approval = json!([{"id": id, "kind": "approval", "stage": stage, "title": "Spec",
        "markdown": id}]);
    yard.write("s1", &approval.to_string(), &["--send"]);
    yard.answer(
        "s1",
        &json!([{"block": id, "verdict": "approved"}]).to_string(),
    );
}

/// Records the `spec-change` view `id` in stage `stage`.
fn viewed(yard: &Yard, stage: &str, id: &str) {
    let view = json!([{"id": id, "kind": "loft", "stage": stage, "view": "spec-change"}]);
    yard.write("s1", &view.to_string(), &[]);
}

#[test]
fn an_approval_counts_for_the_view_recorded_last_only_where_it_was_sent_after_it() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let review = r#"[{"id": "review", "kind": "stage", "title": "Review", "status": "planned"}]"#;
    yard.write("s1", review, &[]);
    let commit = running(&yard, "git commit -m spec");
    viewed(&yard, "build", "v1");
    approved(&yard, "review", "a1");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
    let path = yard.scratch.0.join(PRODUCT);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replacen("name: \"", "name: \"The ", 1)).unwrap();
    viewed(&yard, "build", "v2");
    let reason = denied(&hook(&yard, &commit, None))
        .expect("the approval in the later stage was sent before the view recorded last")
        .to_owned();
    assert!(
        reason.contains("Next: 1. Send an approval after the view"),
        "{reason}"
    );
    approved(&yard, "build", "a2");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn a_withdrawn_approval_does_not_hide_a_later_one_the_person_approved() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().with("M ", PRODUCT);
    let gate = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"},
        {"id": "a1", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "x"}]"#;
    let sent = yard.write("s1", gate, &["--send"]);
    let submission = sent["submission"].as_str().unwrap();
    yard.run(&["withdraw", "--session", "s1", "--submission", submission]);
    let second =
        r#"[{"id": "a2", "kind": "approval", "stage": "build", "title": "Spec", "markdown": "y"}]"#;
    yard.write("s1", second, &["--send"]);
    yard.answer("s1", r#"[{"block": "a2", "verdict": "approved"}]"#);
    let commit = running(&yard, "git commit -m spec");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

#[test]
fn an_approved_plan_that_pre_approves_spec_edits_takes_the_place_of_the_approval() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let plan = r#"[{"id": "p1", "kind": "plan", "stage": "build", "title": "P", "markdown": "x", "preapprovesSpecEdits": true},
        {"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#;
    yard.write("s1", plan, &["--send"]);
    let commit = running(&yard, "git commit -m spec");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some(),
        "a plan not yet approved pre-approves nothing"
    );
    yard.answer("s1", r#"[{"block": "p1", "verdict": "approved"}]"#);
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
}

/// A plan `id` that pre-approves the specification's edits where `preapproves` says so, sent
/// and then decided by the person with `verdict`.
fn decided_plan(yard: &Yard, id: &str, preapproves: bool, verdict: &str) {
    let plan = json!([{"id": id, "kind": "plan", "stage": "build", "title": id, "markdown": "x",
        "preapprovesSpecEdits": preapproves}]);
    yard.write("s1", &plan.to_string(), &["--send"]);
    let answer = json!([{"block": id, "verdict": verdict}]);
    yard.answer("s1", &answer.to_string());
}

#[test]
fn a_rejected_plan_pre_approves_nothing_and_a_later_approved_plan_without_it_ends_the_pre_approval()
{
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with("M ", "spec/products/reading-list/product.yaml");
    let view = r#"[{"id": "v1", "kind": "loft", "stage": "build", "view": "spec-change"}]"#;
    yard.write("s1", view, &[]);
    let commit = running(&yard, "git commit -m spec");
    decided_plan(&yard, "p1", true, "rejected");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "a rejected plan pre-approves nothing"
    );
    decided_plan(&yard, "p2", true, "approved");
    assert_eq!(hook(&yard, &commit, None)["hookOutput"], json!({}));
    decided_plan(&yard, "p3", false, "approved");
    assert!(
        denied(&hook(&yard, &commit, None)).is_some_and(|r| r.contains("spec-commit-before-gate")),
        "a later approved plan without the field ends the pre-approval"
    );
}

#[test]
fn at_warn_a_main_agent_s_turn_in_spec_ends_and_the_breach_is_kept_as_told() {
    let (mut yard, served) = served();
    in_spec(&yard, &served);
    at_level(&mut yard, "warn");
    let stop = input(&yard, "Stop", "s1");
    let ended = hook(&yard, &stop, None);
    assert_ne!(ended["hookOutput"]["decision"], "block", "{ended}");
    assert_eq!(
        guards(&yard),
        [("turn-end-in-spec".to_owned(), "told".to_owned())]
    );
}

#[test]
fn a_main_agent_s_turn_in_spec_is_kept_going_once_and_a_subagent_s_is_not() {
    let (yard, served) = served();
    in_spec(&yard, &served);
    let stop = input(&yard, "Stop", "s1");
    let kept = hook(&yard, &stop, None);
    assert_eq!(kept["hookOutput"]["decision"], "block", "{kept}");
    assert!(
        kept["hookOutput"]["reason"]
            .as_str()
            .unwrap()
            .contains("turn-end-in-spec")
    );
    let mut again = stop.clone();
    again["stop_hook_active"] = json!(true);
    assert_eq!(hook(&yard, &again, None)["hookOutput"], json!({}));
    let mut sub = stop;
    sub["agent_id"] = json!("a-1");
    sub["agent_type"] = json!("Explore");
    assert_eq!(hook(&yard, &sub, None)["hookOutput"], json!({}));
}

#[test]
fn an_edit_in_plan_is_denied_but_for_markdown_and_names_the_plan_to_send() {
    let (yard, served) = served();
    in_plan(&yard, &served);
    let reason = denied(&hook(&yard, &editing(&yard, "src/lib.rs"), None)).map(ToOwned::to_owned);
    assert!(
        reason
            .as_deref()
            .is_some_and(|reason| reason.contains("Send your plan")),
        "{reason:?}"
    );
    assert_eq!(
        hook(&yard, &editing(&yard, "docs/plan.md"), None)["hookOutput"],
        json!({})
    );
}

#[test]
fn a_build_with_no_approved_plan_is_warned_once_in_its_stage_and_the_edit_goes_through() {
    let (yard, _served) = served();
    let first = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert!(denied(&first).is_none());
    assert!(
        context(&first).is_some_and(|text| text.contains("build-without-approved-plan")),
        "{first}"
    );
    let second = hook(&yard, &editing(&yard, "src/main.rs"), None);
    assert_eq!(second["hookOutput"], json!({}));
}

#[test]
fn an_agent_with_no_working_stage_is_warned_of_a_build_with_no_approved_plan_once() {
    let yard = Yard::with_spec();
    let stage = r#"[{"id": "build", "kind": "stage", "title": "Build", "status": "planned"}]"#;
    yard.write("s1", stage, &[]);
    let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let first = hook(&yard, &editing(&yard, "src/lib.rs"), None);
    assert!(
        context(&first).is_some_and(|text| text.contains("build-without-approved-plan")),
        "{first}"
    );
    let second = hook(&yard, &editing(&yard, "src/main.rs"), None);
    assert_eq!(second["hookOutput"], json!({}));
}

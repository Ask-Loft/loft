//! The unchanged worker against the Software Plant's local app-server peer.
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use software_plant::codex::{CodexAppServer, Scenario};

use crate::common::eventually;
use crate::common::served::Served;
use crate::common::yard::Yard;
use crate::yard::codex::{event, hook, state, worker};

fn setup() -> (Yard, CodexAppServer) {
    let yard = Yard::new();
    yard.write(
        "codex-session",
        r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#,
        &["--host", "codex"],
    );
    let server = CodexAppServer::start(Scenario {
        loaded: vec!["codex-session".into()],
        ..Scenario::default()
    });
    (yard, server)
}

fn ready(yard: &Yard) {
    assert!(eventually(
        || state(yard)["usage"]["active"]["codex-session"]["source"] == "subscribed"
    ));
}

fn usage(total: u64) -> Value {
    let last = json!({"inputTokens":100,"cachedInputTokens":30,"cacheWriteInputTokens":0,"outputTokens":5,"reasoningOutputTokens":2,"totalTokens":105});
    let mut cumulative = last.clone();
    cumulative["inputTokens"] = json!(total * 100);
    cumulative["cachedInputTokens"] = json!(total * 30);
    cumulative["outputTokens"] = json!(total * 5);
    cumulative["totalTokens"] = json!(total * 105);
    json!({"method":"thread/tokenUsage/updated","params":{"threadId":"codex-session","turnId":"turn-one","tokenUsage":{"last":last,"total":cumulative}}})
}

fn recorded(yard: &Yard) -> Vec<Value> {
    fs::read_to_string(
        yard.scratch
            .home()
            .join(".yard/events/codex~codex-session.jsonl"),
    )
    .unwrap_or_default()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect()
}

#[test]
fn native_turn_usage_is_normalized_once_and_the_subscription_is_released_on_completion() {
    let (yard, server) = setup();
    let page = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let _worker = worker(&yard, page.port, server.path());
    ready(&yard);
    let mut invalid = usage(1);
    invalid["params"]["tokenUsage"]["last"]["cachedInputTokens"] = json!(101);
    server.emit(&invalid);
    let observed = usage(20);
    server.emit(&observed);
    server.emit(&observed);
    server.emit(&json!({"method":"item/started","params":{"text":"PRIVATE TRANSCRIPT"}}));
    let mut foreign = usage(21);
    foreign["params"]["turnId"] = json!("foreign-turn");
    server.emit(&foreign);
    server.emit(&json!({"method":"turn/completed","params":{"threadId":"codex-session","turn":{"id":"turn-one"}}}));
    assert!(eventually(|| server
        .requests()
        .iter()
        .any(|r| r["method"] == "thread/unsubscribe")));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e["kind"] == "request")));
    let recorded = recorded(&yard);
    let requests: Vec<_> = recorded.iter().filter(|e| e["kind"] == "request").collect();
    assert_eq!(requests.len(), 1, "{recorded:?}");
    assert_eq!(
        requests[0]["tokens"],
        json!({"input":70,"cacheRead":30,"output":5})
    );
    assert_eq!(
        requests[0]["usageSource"],
        json!({"account":"unknown","reported":{"cacheWrite":0}})
    );
    assert_eq!(requests[0]["model"], "test-model");
    assert!(requests[0]["stage"].is_string());
    assert!(!state(&yard).to_string().contains("PRIVATE"));
    assert!(
        !serde_json::to_string(&recorded)
            .unwrap()
            .contains("PRIVATE")
    );
    assert!(eventually(|| {
        crate::common::yard::events::session_file(&yard, "tokens", "codex~codex-session")
            .is_some_and(|totals| totals.contains("input: 70"))
    }));
    let totals =
        crate::common::yard::events::session_file(&yard, "tokens", "codex~codex-session").unwrap();
    assert!(totals.contains("input: 70"), "{totals}");
}

#[test]
fn a_relative_socket_path_is_refused_before_state_or_worker_locks_are_written() {
    let yard = Yard::new();
    let output = yard.run_with(
        &["codex", "watch", "--app-server-socket", "relative.sock"],
        &event(&yard, "UserPromptSubmit").to_string(),
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(!yard.scratch.home().join(".yard/codex").exists());
}

#[test]
fn observer_readiness_does_not_hold_the_hook_lock_or_wait_for_delivery() {
    let (yard, server) = setup();
    hook(&yard, &event(&yard, "SessionStart"));
    let page = Served::start(&yard, &[]);
    let _worker = worker(&yard, page.port, server.path());
    let began = Instant::now();
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    assert!(began.elapsed() < Duration::from_millis(700));
    ready(&yard);
    hook(&yard, &event(&yard, "Interrupt"));
    assert!(eventually(|| server
        .requests()
        .iter()
        .any(|r| r["method"] == "thread/unsubscribe")));
}

#[test]
fn an_unreachable_source_keeps_activity_heartbeats_and_unavailable_usage() {
    let (yard, _) = setup();
    let page = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let _worker = worker(
        &yard,
        page.port,
        Path::new("/tmp/no-loft-codex-source.sock"),
    );
    assert!(eventually(
        || state(&yard)["usage"]["active"]["codex-session"]["source"] != "pending"
    ));
    assert_eq!(
        state(&yard)["usage"]["active"]["codex-session"]["gap"],
        false
    );
    assert!(!recorded(&yard).iter().any(|e| e["kind"] == "request"));
    hook(&yard, &event(&yard, "Stop"));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e["kind"] == "request")));
    let requests: Vec<_> = recorded(&yard)
        .into_iter()
        .filter(|e| e["kind"] == "request")
        .collect();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].get("tokens").is_none());
    assert_eq!(
        yard.home_file("sessions.json")["codex~codex-session"],
        "2026-01-01T00:00:00Z"
    );
}

#[test]
fn source_disconnect_and_worker_restart_preserve_the_checkpoint_and_exact_charge() {
    let (yard, server) = setup();
    let page = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let mut first = worker(&yard, page.port, server.path());
    ready(&yard);
    server.emit(&usage(1));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e.get("tokens").is_some())));
    first.0.kill().unwrap();
    first.0.wait().unwrap();
    let before = server
        .requests()
        .iter()
        .filter(|r| r["method"] == "thread/resume")
        .count();
    let mut second = worker(&yard, page.port, server.path());
    assert!(eventually(|| server
        .requests()
        .iter()
        .filter(|r| r["method"] == "thread/resume")
        .count()
        > before));
    server.emit(&usage(1));
    server.emit(&usage(2));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .filter(|e| e.get("tokens").is_some())
        .count()
        == 2));
    let requests: Vec<_> = recorded(&yard)
        .into_iter()
        .filter(|e| e["kind"] == "request")
        .collect();
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.get("tokens").is_none())
            .count(),
        1
    );
    // Keep the endpoint down: a passing clock can reconnect before a real-time poll sees the gap.
    drop(server);
    assert!(eventually(
        || state(&yard)["usage"]["active"]["codex-session"]["source"] == "unavailable"
    ));
    hook(&yard, &completed(&yard, "late"));
    assert_eq!(
        state(&yard)["usage"]["active"]["codex-session"]["source"],
        "unavailable"
    );
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(eventually(|| second.0.try_wait().unwrap().is_some()));
}

#[test]
fn explicit_native_agents_keep_their_model_stage_and_open_submission_attribution() {
    let yard = Yard::new();
    let identity = [
        "--host",
        "codex",
        "--agent",
        "child",
        "--agent-type",
        "reviewer",
        "--send",
    ];
    let submitted = yard.write("codex-session",r#"[{"id":"review","kind":"stage","title":"Review","status":"active"},{"id":"plan","kind":"plan","stage":"review","title":"Review plan","markdown":"Inspect the change."}]"#,&identity);
    let peer = CodexAppServer::start(Scenario {
        loaded: vec!["child".into()],
        ..Scenario::default()
    });
    let page = Served::start(&yard, &[]);
    let mut input = event(&yard, "UserPromptSubmit");
    input["agent_id"] = json!("child");
    input["agent_type"] = json!("reviewer");
    hook(&yard, &input);
    let _worker = worker(&yard, page.port, peer.path());
    assert!(eventually(
        || state(&yard)["usage"]["active"]["child"]["source"] == "subscribed"
    ));
    let mut observed = usage(1);
    observed["params"]["threadId"] = json!("child");
    peer.emit(&observed);
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e.get("tokens").is_some())));
    let requests = recorded(&yard);
    let request = requests.iter().find(|e| e.get("tokens").is_some()).unwrap();
    assert_eq!(request["agent"], json!({"id":"child","type":"reviewer"}));
    assert_eq!(request["model"], "test-model");
    assert!(request["stage"].is_string());
    assert_eq!(request["submissions"], json!([submitted["submission"]]));
}

fn completed(yard: &Yard, id: &str) -> Value {
    let mut input = event(yard, "PostModelRequest");
    input["request_id"] = json!(id);
    input["thread_id"] = input["session_id"].clone();
    input["status"] = json!("completed");
    input["model"] = json!("actual-model");
    input["token_usage"] = json!({"input_tokens":100, "cached_input_tokens":30,
        "cache_write_input_tokens":7,"output_tokens":5,"reasoning_output_tokens":2,"total_tokens":105});
    input
}

#[test]
fn hook_requests_keep_distinct_ids_and_ignore_replays_without_consuming_a_warning() {
    let (yard, _) = setup();
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let mut before = state(&yard);
    before["page_warning"] = json!("still waiting");
    fs::write(super::state_path(&yard), before.to_string()).unwrap();
    let mut input = completed(&yard, "PRIVATE-request");
    input["error"] = json!("PRIVATE error");
    input["transcript_path"] = json!("/PRIVATE/transcript");
    input["prompt"] = json!("PRIVATE prompt");
    assert_eq!(hook(&yard, &input)["hookOutput"], json!({}));
    hook(&yard, &completed(&yard, "second"));
    hook(&yard, &input);
    let after = state(&yard);
    assert_eq!(after["page_warning"], before["page_warning"]);
    assert_eq!(after["notifications"], before["notifications"]);
    assert!(!after.to_string().contains("PRIVATE"));
    let requests: Vec<_> = after["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "request")
        .collect();
    assert_eq!(requests.len(), 2);
    assert_ne!(requests[0]["eventId"], requests[1]["eventId"]);
    for r in requests {
        assert_eq!(r["model"], "actual-model");
        assert_eq!(
            r["tokens"],
            json!({"input":70,"cacheRead":30,"cacheWrite":7,"output":5})
        );
        assert_eq!(r["usageSource"], json!({"account":"unknown"}));
    }
}

#[test]
fn a_missing_socket_waits_for_the_hook_and_a_restarted_worker_cannot_switch_sources() {
    let (yard, server) = setup();
    let page = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let mut first = worker(&yard, page.port, &yard.scratch.home().join("missing.sock"));
    assert!(eventually(
        || state(&yard)["usage"]["active"]["codex-session"]["source"] != "pending"
    ));
    let input = completed(&yard, "one");
    hook(&yard, &input);
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e.get("tokens").is_some())));
    first.0.kill().unwrap();
    first.0.wait().unwrap();
    let _next = worker(&yard, page.port, server.path());
    hook(&yard, &input);
    hook(&yard, &completed(&yard, "two"));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .filter(|e| e.get("tokens").is_some())
        .count()
        == 2));
    hook(&yard, &event(&yard, "Stop"));
    assert!(eventually(|| {
        state(&yard)["usage"]["active"]["codex-session"].is_null()
    }));
    assert_eq!(
        recorded(&yard)
            .iter()
            .filter(|e| e["kind"] == "request")
            .count(),
        2
    );
    // The independent notification connection can resume the same thread.
    // Only the usage observer reads the account.
    assert!(
        !server
            .requests()
            .iter()
            .any(|r| r["method"] == "account/read")
    );
}

#[test]
fn an_unserved_subagent_turn_counts_only_its_own_requests_in_the_open_submission() {
    let yard = Yard::new();
    let submission=yard.write("codex-session",r#"[{"id":"review","kind":"stage","title":"Review","status":"active"},{"id":"plan","kind":"plan","stage":"review","title":"Review","markdown":"Inspect."}]"#,
        &["--host","codex","--agent","child","--agent-type","reviewer","--send"]);
    let server = CodexAppServer::start(Scenario {
        loaded: vec!["other".into()],
        ..Scenario::default()
    });
    let page = Served::start(&yard, &[]);
    let mut prompt = event(&yard, "UserPromptSubmit");
    prompt["agent_id"] = json!("child");
    prompt["agent_type"] = json!("reviewer");
    hook(&yard, &prompt);
    let _worker = worker(&yard, page.port, server.path());
    assert!(eventually(
        || state(&yard)["usage"]["active"]["child"]["source"] == "waiting"
    ));
    let mut input = completed(&yard, "id");
    input["agent_id"] = json!("child");
    input["agent_type"] = json!("reviewer");
    hook(&yard, &input);
    input["thread_id"] = json!("child");
    input["request_id"] = json!("child-request");
    hook(&yard, &input);
    hook(&yard, &input);
    assert!(eventually(|| crate::common::yard::events::session_file(
        &yard,
        "tokens",
        "codex~codex-session"
    )
    .is_some_and(|s| s.contains("input: 70"))));
    let requests: Vec<_> = recorded(&yard)
        .into_iter()
        .filter(|e| e["kind"] == "request")
        .collect();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request["agent"], json!({"id":"child","type":"reviewer"}));
    assert_eq!(request["model"], "actual-model");
    assert!(request["stage"].is_string());
    assert_eq!(request["submissions"], json!([submission["submission"]]));
}

#[test]
fn a_silent_subscribed_socket_cannot_hide_a_completed_hook_request() {
    let (yard, server) = setup();
    let page = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "UserPromptSubmit"));
    let _worker = worker(&yard, page.port, server.path());
    ready(&yard);
    hook(&yard, &completed(&yard, "first"));
    hook(&yard, &event(&yard, "Stop"));
    assert!(eventually(|| recorded(&yard)
        .iter()
        .any(|e| e["kind"] == "turn.end")
        && state(&yard)["usage"]["active"]["codex-session"].is_null()
        && state(&yard)["events"] == json!([])
        && state(&yard)["in_flight"] == json!([])));
    let requests: Vec<_> = recorded(&yard)
        .into_iter()
        .filter(|e| e["kind"] == "request")
        .collect();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["tokens"]["input"], 70);
}

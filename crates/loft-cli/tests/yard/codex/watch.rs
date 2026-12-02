//! Worker lifecycle and recovery against the actual local Yard page server.

use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};
use yardlog_store::lock;

use crate::common::served::{LOOPBACK, Served, free_port, machine_address, within};
use crate::common::yard::Yard;
use crate::yard::codex::{Worker, event, hook, watch};

fn worker<'a>(yard: &'a Yard, input: &Value, port: u16) -> Worker<'a> {
    watch(yard, input, &yard.clock, &["--port", &port.to_string()])
}

fn events(yard: &Yard) -> Vec<Value> {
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
fn a_codex_worker_delivers_activity_and_recovers_a_stopped_page_server() {
    let yard = Yard::new();
    yard.write(
        "codex-session",
        r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#,
        &["--host", "codex"],
    );
    let mut served = Served::start(&yard, &[]);
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let mut running = worker(&yard, &input, served.port);
    assert!(within(Duration::from_secs(5), || !events(&yard).is_empty()));
    assert!(within(Duration::from_secs(3), || {
        let state = crate::yard::codex::state(&yard);
        state["events"].as_array().unwrap().is_empty()
            && state["in_flight"].as_array().unwrap().is_empty()
    }));
    assert_eq!(events(&yard)[0]["kind"], "turn.start");
    assert_eq!(
        yard.home_file("sessions.json")["codex~codex-session"],
        "2026-01-01T00:00:00Z"
    );
    let original = served.child.id();
    served.child.kill().unwrap();
    served.child.wait().unwrap();
    let mut end = event(&yard, "Stop");
    end["last_assistant_message"] = json!("PRIVATE MESSAGE");
    hook(&yard, &end);
    let recovered = within(Duration::from_secs(10), || {
        events(&yard)
            .iter()
            .any(|event| event["kind"] == "turn.end")
    });
    assert!(
        recovered,
        "events: {:?}; state: {}; server: {}; worker: {:?}",
        events(&yard),
        crate::yard::codex::state(&yard),
        yard.home_file("server.json"),
        running.0.try_wait()
    );
    assert_ne!(yard.home_file("server.json")["pid"], original);
    assert_eq!(events(&yard).last().unwrap()["kind"], "turn.end");
    assert!(
        !serde_json::to_string(&events(&yard))
            .unwrap()
            .contains("PRIVATE")
    );
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(within(Duration::from_secs(3), || running
        .0
        .try_wait()
        .unwrap()
        .is_some()));
    assert!(!lock::is_held(&yard.scratch.home().join(".yard/server.lock")).unwrap());
}

#[test]
fn a_page_server_a_codex_worker_starts_listens_on_the_loopback_interface_alone() {
    let yard = Yard::opted_in();
    let port = free_port();
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let mut running = worker(&yard, &input, port);
    let named = yard.scratch.home().join(".yard/server.json");
    assert!(within(Duration::from_secs(10), || named.exists()
        && TcpStream::connect((LOOPBACK, port)).is_ok()));
    let machine = SocketAddr::new(machine_address(), port);
    assert!(TcpStream::connect_timeout(&machine, Duration::from_secs(5)).is_err());
    assert_eq!(yard.home_file("server.json")["listen"], json!([]));
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(within(Duration::from_secs(3), || running
        .0
        .try_wait()
        .unwrap()
        .is_some()));
}

#[test]
fn codex_workers_are_unique_per_session_and_one_session_end_leaves_the_other_running() {
    let yard = Yard::opted_in();
    let served = Served::start(&yard, &[]);
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let mut one = worker(&yard, &input, served.port);
    let held = yard
        .scratch
        .home()
        .join(".yard/codex/codex-session/worker.lock");
    assert!(within(Duration::from_secs(3), || held.exists()
        && lock::is_held(&held).unwrap()));
    let mut duplicate = worker(&yard, &input, served.port);
    assert!(within(Duration::from_secs(3), || duplicate
        .0
        .try_wait()
        .unwrap()
        .is_some()));
    let mut second = input.clone();
    second["session_id"] = json!("second-session");
    hook(&yard, &second);
    let mut two = worker(&yard, &second, served.port);
    let other_lock = yard
        .scratch
        .home()
        .join(".yard/codex/second-session/worker.lock");
    assert!(within(Duration::from_secs(3), || other_lock.exists()
        && lock::is_held(&other_lock).unwrap()));
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(within(Duration::from_secs(3), || one
        .0
        .try_wait()
        .unwrap()
        .is_some()));
    assert!(two.0.try_wait().unwrap().is_none());
    assert!(lock::is_held(&other_lock).unwrap());
    assert_eq!(served.get("/api/version").status, 200);
    second["hook_event_name"] = json!("SessionEnd");
    hook(&yard, &second);
    assert!(within(Duration::from_secs(3), || two
        .0
        .try_wait()
        .unwrap()
        .is_some()));
}

#[test]
fn a_resumed_codex_worker_can_start_before_the_other_startup_hook_clears_the_stop_request() {
    let yard = Yard::opted_in();
    let served = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "SessionEnd"));
    let input = event(&yard, "SessionStart");
    let mut resumed = worker(&yard, &input, served.port);
    let heard = yard.scratch.home().join(".yard/sessions.json");
    assert!(within(Duration::from_secs(3), || heard.exists()));
    assert_eq!(
        yard.home_file("sessions.json")["codex~codex-session"],
        "2026-01-01T00:00:00Z"
    );
    assert!(resumed.0.try_wait().unwrap().is_none());
}

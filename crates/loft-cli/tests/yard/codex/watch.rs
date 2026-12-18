//! Worker lifecycle and recovery against the actual local Yard page server.

use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use loft_ports::lock;
use serde_json::{Value, json};

use crate::common::eventually;
use crate::common::served::{LOOPBACK, Served, free_port, machine_address};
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
    assert!(eventually(|| !events(&yard).is_empty()));
    assert!(eventually(|| {
        let state = super::state(&yard);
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
    let recovered = eventually(|| {
        events(&yard)
            .iter()
            .any(|event| event["kind"] == "turn.end")
    });
    assert!(
        recovered,
        "events: {:?}; state: {}; server: {}; worker: {:?}",
        events(&yard),
        super::state(&yard),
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
    assert!(eventually(|| running.0.try_wait().unwrap().is_some()));
    assert!(lock::is_held(&yard.scratch.home().join(".yard/server.lock")).unwrap());
    assert_eq!(yard.loft(&["yard", "start"])["port"], served.port);
}

#[test]
fn a_page_server_a_codex_worker_starts_listens_on_the_loopback_interface_alone() {
    let yard = Yard::opted_in();
    let port = free_port();
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let mut running = worker(&yard, &input, port);
    let named = yard.scratch.home().join(".yard/server.json");
    assert!(eventually(
        || named.exists() && TcpStream::connect((LOOPBACK, port)).is_ok()
    ));
    let machine = SocketAddr::new(machine_address(), port);
    assert!(TcpStream::connect_timeout(&machine, Duration::from_secs(5)).is_err());
    assert_eq!(yard.home_file("server.json")["listen"], json!([]));
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(eventually(|| running.0.try_wait().unwrap().is_some()));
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
    assert!(eventually(|| held.exists() && lock::is_held(&held).unwrap()));
    let mut duplicate = worker(&yard, &input, served.port);
    assert!(eventually(|| duplicate.0.try_wait().unwrap().is_some()));
    let mut second = input.clone();
    second["session_id"] = json!("second-session");
    hook(&yard, &second);
    let mut two = worker(&yard, &second, served.port);
    let other_lock = yard
        .scratch
        .home()
        .join(".yard/codex/second-session/worker.lock");
    assert!(eventually(
        || other_lock.exists() && lock::is_held(&other_lock).unwrap()
    ));
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(eventually(|| one.0.try_wait().unwrap().is_some()));
    assert!(two.0.try_wait().unwrap().is_none());
    assert!(lock::is_held(&other_lock).unwrap());
    assert_eq!(served.get("/api/version").status, 200);
    second["hook_event_name"] = json!("SessionEnd");
    hook(&yard, &second);
    assert!(eventually(|| two.0.try_wait().unwrap().is_some()));
}

#[test]
fn a_resumed_codex_worker_can_start_before_the_other_startup_hook_clears_the_stop_request() {
    let yard = Yard::opted_in();
    let served = Served::start(&yard, &[]);
    hook(&yard, &event(&yard, "SessionEnd"));
    let input = event(&yard, "SessionStart");
    let mut resumed = worker(&yard, &input, served.port);
    let heard = yard.scratch.home().join(".yard/sessions.json");
    assert!(eventually(|| heard.exists()));
    assert_eq!(
        yard.home_file("sessions.json")["codex~codex-session"],
        "2026-01-01T00:00:00Z"
    );
    assert!(resumed.0.try_wait().unwrap().is_none());
}

#[test]
fn an_agent_tagged_session_end_leaves_the_parent_and_its_sibling_running() {
    let yard = Yard::opted_in();
    let mut start = event(&yard, "SubagentStart");
    start["agent_type"] = json!("explorer");
    for id in ["first", "sibling"] {
        start["agent_id"] = json!(id);
        hook(&yard, &start);
    }
    let port = free_port();
    let mut running = worker(&yard, &start, port);
    assert!(eventually(|| TcpStream::connect((LOOPBACK, port)).is_ok()));
    assert!(eventually(|| yard.home_file("server.json")["port"] == port));
    let before = yard.home_file("server.json");
    let mut end = event(&yard, "SessionEnd");
    end["agent_id"] = json!("first");
    hook(&yard, &end);
    assert_ne!(super::state(&yard)["stopped"], true);
    assert_eq!(super::state(&yard)["subagents"]["sibling"], "explorer");
    assert!(super::state(&yard)["subagents"].get("first").is_none());
    let outside = Yard::new();
    end["cwd"] = json!(outside.scratch.0);
    end["agent_id"] = json!("sibling");
    let mut command = yard.scratch.command(Some(&outside.git), &yard.clock);
    let path = yard.scratch.home().join("end.json");
    fs::write(&path, end.to_string()).unwrap();
    assert!(
        command
            .args(["yard", "codex", "hook", "--input"])
            .arg(path)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_ne!(super::state(&yard)["stopped"], true);
    assert!(running.0.try_wait().unwrap().is_none());
    {
        let path = super::state_path(&yard);
        let _held = lock::lock(&path.with_file_name("state.lock")).unwrap();
        fs::write(path, "invalid").unwrap();
    }
    assert!(eventually(|| running.0.try_wait().unwrap().is_some()));
    assert_eq!(yard.home_file("server.json"), before);
    assert!(TcpStream::connect((LOOPBACK, port)).is_ok());
}

#[test]
fn only_fresh_main_startup_after_a_deliberate_stop_resumes_automatic_service() {
    let yard = Yard::opted_in();
    let mut input = event(&yard, "SessionStart");
    input["source"] = json!("startup");
    hook(&yard, &input);
    assert!(yard.run(&["stop"]).status.success());
    let paused = yard.scratch.home().join(".yard/paused.json");
    hook(&yard, &input);
    assert!(paused.exists());
    input["session_id"] = json!("new");
    for source in ["resume", "clear", "", "compact"] {
        input["source"] = json!(source);
        hook(&yard, &input);
        assert!(paused.exists());
    }
    input["source"] = json!("startup");
    input["agent_id"] = json!("agent");
    hook(&yard, &input);
    assert!(paused.exists());
    input.as_object_mut().unwrap().remove("agent_id");
    hook(&yard, &input);
    assert!(!paused.exists());
}

#[test]
fn a_worker_start_failure_is_reported_once_and_keeps_activity_queued() {
    let yard = Yard::opted_in();
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port();
    let _worker = worker(&yard, &input, port);
    assert!(eventually(
        || super::state(&yard)["page_warning"].is_string()
    ));
    let output = hook(&yard, &input);
    let message = output["hookOutput"]["systemMessage"].as_str().unwrap();
    assert!(message.contains("loft yard doctor") && message.contains(&port.to_string()));
    assert!(!message.contains("codex-session"));
    assert!(
        hook(&yard, &input)["hookOutput"]
            .get("systemMessage")
            .is_none()
    );
    assert!(
        super::state(&yard)["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "turn.start")
    );
}

#[test]
fn a_concurrent_doctor_probe_cannot_cancel_the_only_worker() {
    let yard = Yard::opted_in();
    let served = Served::start(&yard, &[]);
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let path = yard
        .scratch
        .home()
        .join(".yard/codex/codex-session/worker.lock");
    let probe = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .unwrap();
    probe.lock_shared().unwrap();
    let mut running = worker(&yard, &input, served.port);
    std::thread::sleep(Duration::from_millis(250));
    drop(probe);
    assert!(eventually(|| lock::is_held(&path).unwrap()));
    hook(&yard, &event(&yard, "SessionEnd"));
    assert!(eventually(|| running.0.try_wait().unwrap().is_some()));
}

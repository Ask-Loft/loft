//! Regression cases for handoff, diagnostics, and lifetime across hosts.
use crate::common::served::{Served, free_port};
use crate::common::yard::{Yard, document};
use crate::common::{eventually, within};
use loft_ports::lock;
use serde_json::json;
use std::fs;
use std::net::TcpListener;
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn replacement(pending: bool, conflict: bool) {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let held = lock::lock(&home.join("server.lock")).unwrap();
    let port = free_port();
    let text = port.to_string();
    let mut args = vec!["serve", "--port", &text];
    let mut record = json!({"pid":42,"version":VERSION,"port":port,"listen":["::1"]});
    if pending {
        record["version"] = json!("0.0.1");
        record.as_object_mut().unwrap().remove("port");
        args.push("--join");
    } else if conflict {
        args.extend(["--replace", "--listen", "::1"]);
        record["listen"] = json!([]);
    }
    fs::write(home.join("server.json"), record.to_string()).unwrap();
    let child = yard.spawn(&args);
    if pending {
        assert!(eventually(
            || lock::is_held(&home.join("lifecycle.lock")).unwrap()
        ));
        std::thread::sleep(Duration::from_millis(200));
        record["port"] = json!(port);
        record["listen"] = json!([]);
        fs::write(home.join("server.json"), record.to_string()).unwrap();
    }
    assert!(eventually(|| home.join("stop.json").exists()));
    let _busy = conflict.then(|| TcpListener::bind(("::1", port)).unwrap());
    drop(held);
    assert!(eventually(
        || yard.home_file("server.json")["instance"].is_string()
    ));
    assert!(yard.run(&["stop"]).status.success());
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(i32::from(conflict)));
    assert_eq!(yard.home_file("server.json")["listen"], json!([]));
}

#[test]
fn an_upgrade_joins_the_final_registration_after_a_pending_start() {
    replacement(true, false);
}
#[test]
fn explicit_loopback_recovery_never_reopens_a_saved_listener() {
    replacement(false, false);
}
#[test]
fn a_restored_foreground_server_preserves_the_failed_replacement_exit_code() {
    replacement(false, true);
}

#[test]
fn an_explicit_start_has_one_deadline_for_both_locks() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let server = lock::lock(&home.join("server.lock")).unwrap();
    let transition = lock::lock(&home.join("lifecycle.lock")).unwrap();
    let start = Instant::now();
    let mut child = yard.spawn(&["start", "--port", &free_port().to_string()]);
    std::thread::sleep(Duration::from_secs(2));
    drop(transition);
    let status = child.wait().unwrap();
    let elapsed = start.elapsed();
    assert_eq!(status.code(), Some(1));
    assert!(elapsed < Duration::from_secs(11), "{elapsed:?}");
    // Leave the lock held until the independent process has finished waiting too.
    assert!(eventually(
        || !lock::is_held(&home.join("lifecycle.lock")).unwrap()
    ));
    drop(server);
}

#[test]
fn automatic_retry_expires_even_when_the_build_timestamp_is_fixed() {
    let yard = Yard::new();
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port().to_string();
    let args = [
        "serve",
        "--background",
        "--session",
        "caller",
        "--port",
        &port,
    ];
    assert!(!yard.run(&args).status.success());
    drop(busy);
    assert!(!yard.run(&args).status.success());
    std::thread::sleep(Duration::from_millis(5100));
    let output = yard.run(&args);
    assert!(yard.run(&["stop"]).status.success());
    assert_eq!(document("serve", &output)["outcome"], "running");
}

#[test]
fn a_session_start_does_not_wait_for_a_server_handoff() {
    let yard = Yard::opted_in();
    let home = yard.scratch.home().join(".yard");
    let held = lock::lock(&home.join("lifecycle.lock")).unwrap();
    let path = home.join("start.json");
    let startup = json!({
        "session_id":"fixture","cwd":yard.scratch.0,
        "source":"startup","hook_event_name":"SessionStart"
    });
    fs::write(&path, startup.to_string()).unwrap();
    let mut child = yard.spawn(&["claude", "hook", "--input", path.to_str().unwrap()]);
    let prompt = within(Duration::from_secs(1), || {
        child.try_wait().unwrap().is_some()
    });
    drop(held);
    assert!(child.wait().unwrap().success());
    assert!(prompt);
}

#[test]
fn the_server_must_be_able_to_register_the_tree_before_page_prints_a_link() {
    let yard = Yard::new();
    let server = Served::start_with(&yard, free_port(), &[("PATH", "")], &[]);
    let output = yard.run(&["page"]);
    assert_eq!(output.status.code(), Some(1));
    let page = document("page", &output);
    assert_eq!(page["page"], json!({"available":false,"port":server.port}));
}

#[test]
fn a_background_launch_releases_its_callers_output_pipes_while_serving() {
    let yard = Yard::new();
    let child = yard.spawn(&["start", "--port", &free_port().to_string()]);
    let read = std::thread::spawn(move || child.wait_with_output().unwrap());
    let ready = within(Duration::from_secs(5), || read.is_finished());
    let running = lock::is_held(&yard.scratch.home().join(".yard/server.lock")).unwrap();
    assert!(yard.run(&["stop"]).status.success());
    let output = read.join().unwrap();
    assert!(ready && running && output.status.success());
}

#[test]
fn legacy_stop_cleanup_leaves_a_later_replacement_request_intact() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let held = lock::lock(&home.join("server.lock")).unwrap();
    let server = json!({"pid":42,"version":"0.0.1","port":free_port()});
    fs::write(home.join("server.json"), server.to_string()).unwrap();
    let child = yard.spawn(&["stop"]);
    let path = home.join("stop.json");
    assert!(eventually(|| path.exists()));
    let later = json!({"target":42,"pid":43,"version":"2.2.1","replace":true});
    loft_ports::sync::replace_synced(&path, later.to_string().as_bytes(), false).unwrap();
    drop(held);
    assert!(child.wait_with_output().unwrap().status.success());
    assert_eq!(yard.home_file("stop.json"), later);
}

#[test]
fn a_slow_event_acknowledgment_does_not_time_out_with_the_health_probe() {
    let (yard, server) = crate::common::yard::events::open();
    let home = yard.scratch.home().join(".yard");
    let lock = lock::lock(&home.join("lock")).unwrap();
    let path = home.join("batch.json");
    let event =
        crate::common::yard::events::event(&yard, "turn.start", 1, &json!({"eventId":"slow"}));
    fs::write(&path, json!([event]).to_string()).unwrap();
    let port = server.port.to_string();
    let args = [
        "claude",
        "hook",
        "--post",
        "/api/events",
        "--port",
        &port,
        "--input",
        path.to_str().unwrap(),
    ];
    let child = yard.spawn(&args);
    std::thread::sleep(Duration::from_millis(1500));
    drop(lock);
    assert!(child.wait_with_output().unwrap().status.success());
    assert!(yard.run(&args).status.success());
    let events = fs::read_to_string(home.join("events/s1.jsonl")).unwrap();
    assert_eq!(events.matches("turn.start").count(), 1);
}

#[test]
fn a_stalled_session_admission_cannot_block_a_deliberate_stop_indefinitely() {
    let mut yard = Yard::new();
    yard.clock = yard.clock.passing();
    let home = yard.scratch.home().join(".yard");
    let held = lock::lock(&home.join("startup.lock")).unwrap();
    let mut child = yard.spawn(&["stop"]);
    let bounded = within(Duration::from_secs(2), || {
        child.try_wait().unwrap().is_some()
    });
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert!(bounded);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("startup.lock"));
}

#[test]
fn a_late_successor_leaves_the_original_server_running() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let held = lock::lock(&home.join("server.lock")).unwrap();
    let port = free_port();
    let old = json!({"pid":42,"version":VERSION,"instance":"original","port":port});
    fs::write(home.join("server.json"), old.to_string()).unwrap();
    let result = yard.run(&[
        "serve",
        "--independent",
        "command",
        "--remaining-ms",
        "25",
        "--replace",
        "--port",
        &port.to_string(),
    ]);
    assert_eq!(result.status.code(), Some(1));
    assert!(!home.join("stop.json").exists());
    assert_eq!(yard.home_file("server.json"), old);
    drop(held);
}

#[test]
fn adapter_registration_obeys_the_deadline_while_the_home_is_busy() {
    for flag in ["--session", "--tree"] {
        let mut yard = Yard::new();
        yard.clock = yard.clock.passing();
        let home = yard.scratch.home().join(".yard");
        let held = lock::lock(&home.join("lock")).unwrap();
        let value = if flag == "--session" {
            "test"
        } else {
            yard.scratch.0.to_str().unwrap()
        };
        let mut child = yard.spawn(&[
            "serve",
            "--background",
            flag,
            value,
            "--port",
            &free_port().to_string(),
        ]);
        let bounded = within(Duration::from_secs(2), || {
            child.try_wait().unwrap().is_some()
        });
        if !bounded {
            let _ = child.kill();
        }
        drop(held);
        let output = child.wait_with_output().unwrap();
        assert!(bounded, "{flag}");
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stdout).contains("lock"));
        assert!(!home.join("server.json").exists());
    }
}

#[test]
fn a_replayed_startup_cannot_undo_a_stop_after_admission_contention() {
    let yard = Yard::opted_in();
    let home = yard.scratch.home().join(".yard");
    let path = home.join("event.json");
    let held = lock::lock(&home.join("startup.lock")).unwrap();
    let input = json!({"session_id":"fixture","cwd":yard.scratch.0,"source":"startup","hook_event_name":"SessionStart"});
    fs::write(&path, input.to_string()).unwrap();
    let args = ["claude", "hook", "--input", path.to_str().unwrap()];
    assert!(yard.run(&args).status.success());
    drop(held);
    assert!(yard.run(&["stop"]).status.success());
    assert!(yard.run(&args).status.success());
    assert!(home.join("paused.json").exists());
}

#[test]
fn the_next_automatic_start_honors_a_fresh_session_even_after_contention() {
    let yard = Yard::opted_in();
    let home = yard.scratch.home().join(".yard");
    assert!(yard.run(&["stop"]).status.success());
    let path = home.join("event.json");
    let held = lock::lock(&home.join("startup.lock")).unwrap();
    let input = json!({"session_id":"new","cwd":yard.scratch.0,"source":"startup","hook_event_name":"SessionStart"});
    fs::write(&path, input.to_string()).unwrap();
    assert!(
        yard.run(&["claude", "hook", "--input", path.to_str().unwrap()])
            .status
            .success()
    );
    drop(held);
    let output = yard.run(&[
        "serve",
        "--session",
        "new",
        "--background",
        "--port",
        &free_port().to_string(),
    ]);
    assert!(yard.run(&["stop"]).status.success());
    assert_eq!(document("serve", &output)["outcome"], "running");
}

#[test]
fn the_claude_relay_reaches_the_registered_port_even_with_a_stale_setting() {
    let yard = Yard::new();
    let server = Served::start(&yard, &[]);
    let home = yard.scratch.home().join(".yard");
    let path = home.join("heard.json");
    fs::write(
        &path,
        json!({"session":"relay","host":"claude-code"}).to_string(),
    )
    .unwrap();
    let result = yard.run(&[
        "claude",
        "hook",
        "--post",
        "/api/heard",
        "--port",
        &free_port().to_string(),
        "--input",
        path.to_str().unwrap(),
    ]);
    assert!(result.status.success());
    assert!(yard.home_file("sessions.json")["relay"].is_string());
    assert_eq!(server.get("/api/version").status, 200);
}

#[test]
fn a_registration_timeout_reports_the_verified_port_and_the_step_that_timed_out() {
    let yard = Yard::new();
    let server = Served::start(&yard, &[]);
    let held = lock::lock(&yard.scratch.home().join(".yard/lock")).unwrap();
    let result = yard.run(&["page", "--port", &free_port().to_string()]);
    drop(held);
    let doc = document("page", &result);
    assert_eq!(doc["outcome"], "unavailable");
    assert_eq!(doc["page"]["port"], server.port);
    assert!(
        doc["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("register")
    );
    assert_eq!(server.get("/api/version").status, 200);
}

#[test]
fn an_unavailable_page_rejects_two_otherwise_valid_errors() {
    let yard = Yard::new();
    assert!(yard.run(&["stop"]).status.success());
    let mut doc = document("page", &yard.run(&["page"]));
    let err = doc["errors"][0].clone();
    assert!(err["message"].is_string());
    doc["errors"] = json!([err, err]);
    let schema = serde_json::from_str(crate::schema_json!("yard-page")).unwrap();
    assert!(
        crate::common::schema::violations(&doc, &schema)
            .iter()
            .any(|message| message.contains("/errors: more than 1 items"))
    );
}

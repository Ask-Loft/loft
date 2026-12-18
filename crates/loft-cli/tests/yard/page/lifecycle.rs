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

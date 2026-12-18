//! Independent page server startup and recovery.
use crate::common::served::Served;
use crate::common::yard::Yard;
use serde_json::json;
use std::fs;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[test]
fn health_identifies_only_the_current_server_and_never_its_token() {
    let yard = Yard::new();
    let first = Served::start(&yard, &[]);
    let named = yard.home_file("server.json");
    let response = first.get("/api/health");
    assert_eq!(response.status, 200);
    let id = named["instance"].as_str().unwrap();
    assert!(uuid::Uuid::parse_str(id).is_ok());
    assert_eq!(response.json(), json!({"instance": id, "version": VERSION}));
    drop(first);
    let second = Served::start(&yard, &[]);
    assert_ne!(second.get("/api/health").json()["instance"], id);
    fs::write(
        yard.scratch.home().join(".yard").join("server.json"),
        named.to_string(),
    )
    .unwrap();
    assert_eq!(second.get("/api/health").status, 503);
}

// Never leave a detached fixture serving after an assertion fails.
struct Independent(Yard);

impl Drop for Independent {
    fn drop(&mut self) {
        let _ = self.0.run(&["stop"]);
    }
}

impl Independent {
    fn run(&self, args: &[&str], outcome: &str) -> serde_json::Value {
        let output = self.0.run(args);
        let doc: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&output.stderr)));
        assert_eq!(doc["outcome"], outcome, "{doc}");
        assert_eq!(
            output.status.success(),
            !matches!(outcome, "error" | "unavailable")
        );
        doc
    }
}

#[test]
fn competing_starts_join_one_independent_server_and_only_explicit_start_resumes_it() {
    let fixture = Independent(Yard::new());
    let port = crate::common::served::free_port();
    let port_text = port.to_string();
    let args = [
        "serve",
        "--background",
        "--join",
        "--session",
        "alpha",
        "--port",
        &port_text,
    ];
    let mut racing = fixture.0.spawn(&args);
    let doc = fixture.run(&["start", "--port", &port_text], "running");
    assert_eq!(doc["port"], port);
    assert!(racing.wait().unwrap().success());
    let named = fixture.0.home_file("server.json");
    assert_eq!(fixture.run(&["start"], "running")["port"], port);
    assert_eq!(fixture.run(&args, "running")["port"], port);
    assert_eq!(fixture.0.home_file("server.json"), named);
    fixture.run(&["stop"], "stopped");
    fixture.run(&["stop"], "stopped");
    assert!(fixture.run(&args, "stopped").get("url").is_none());
    fixture.run(
        &["serve", "--session", "old", "--port", &port_text],
        "stopped",
    );
    fixture.run(&["page", "--port", &port_text], "unavailable");
    assert!(!fixture.0.scratch.home().join(".yard/stop.json").exists());
    fixture.run(&["start", "--port", &port_text], "running");
    assert_ne!(
        fixture.0.home_file("server.json")["instance"],
        named["instance"]
    );
}

#[test]
fn a_page_request_starts_the_server_and_a_failed_replacement_preserves_it() {
    let fixture = Independent(Yard::new());
    let port = crate::common::served::free_port();
    let page = fixture.run(&["page", "--port", &port.to_string()], "page");
    assert_eq!(page["page"]["port"], port);
    let named = fixture.0.home_file("server.json");
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = other.local_addr().unwrap().port().to_string();
    let failure = fixture.run(
        &["serve", "--background", "--replace", "--port", &busy],
        "error",
    );
    assert!(failure.to_string().contains(&busy));
    assert_eq!(fixture.run(&["start"], "running")["port"], port);
    assert_eq!(named, fixture.0.home_file("server.json"));
}

#[test]
fn wildcard_addresses_are_refused_even_beside_a_valid_address() {
    let yard = Yard::new();
    for wildcard in ["0.0.0.0", "::", "::ffff:0.0.0.0", "::ffff:0:0"] {
        let output = yard.run(&[
            "serve", "--listen", "::1", "--listen", wildcard, "--port", "0",
        ]);
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("for security reasons"));
    }
}

#[test]
fn canceling_an_upgrade_requester_does_not_cancel_its_successor() {
    let fixture = Independent(Yard::new());
    let home = fixture.0.scratch.home().join(".yard");
    let port = crate::common::served::free_port();
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"pid":42,"version":"0.0.1","port":port}).to_string(),
    )
    .unwrap();
    let mut initiator = fixture.0.spawn(&[
        "serve",
        "--background",
        "--join",
        "--port",
        &port.to_string(),
    ]);
    assert!(crate::common::eventually(|| home
        .join("stop.json")
        .is_file()));
    let request = fixture.0.home_file("stop.json");
    assert_ne!(request["pid"], initiator.id());
    initiator.kill().unwrap();
    initiator.wait().unwrap();
    drop(held);
    assert!(crate::common::eventually(|| std::net::TcpStream::connect(
        ("127.0.0.1", port)
    )
    .is_ok()));
    assert!(crate::common::eventually(|| fixture
        .0
        .home_file("server.json")["port"]
        == port
        && !home.join("stop.json").exists()));
    let before = fixture.0.home_file("server.json");
    let stale = json!({"instance":"obsolete","target":before["pid"],"replace":true});
    fs::write(home.join("stop.json"), stale.to_string()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(550));
    assert_eq!(fixture.run(&["start"], "running")["port"], port);
    assert_eq!(fixture.0.home_file("server.json"), before);
}

#[test]
fn repeated_automatic_failures_back_off_and_explicit_recovery_resets_the_delay() {
    let fixture = Independent(Yard::new());
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = other.local_addr().unwrap().port().to_string();
    let args = [
        "serve",
        "--background",
        "--session",
        "private-name",
        "--join",
        "--port",
        &port,
    ];
    fixture.run(&args, "error");
    fixture.run(&args, "error");
    let history = || fixture.0.home_file("server-history.json");
    assert_eq!(history()[0]["count"], 1);
    assert!(!history().to_string().contains("private-name"));
    for _ in 0..2 {
        fixture.run(&["start", "--port", &port], "error");
    }
    assert_eq!(history()[0]["count"], 3);
    drop(other);
    fixture.run(&args, "error");
    fixture.run(&["start", "--port", &port], "running");
    fixture.run(&args, "running");
    assert_eq!(history()[1]["outcome"], "running");
}

#[test]
fn a_wrong_listener_receives_only_bounded_probes_and_never_private_data() {
    use std::io::{Read, Write};
    let fixture = Independent(Yard::new());
    let home = fixture.0.scratch.home().join(".yard");
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"pid":92,"instance":"server-a","version":VERSION,"port":port}).to_string(),
    )
    .unwrap();
    fs::write(home.join("token"), "private-token").unwrap();
    let child = fixture.0.spawn(&[
        "serve",
        "--session",
        "private-name",
        "--join",
        "--port",
        &port.to_string(),
    ]);
    socket.set_nonblocking(true).unwrap();
    for answer in [
        "HTTP/1.1 302 Found\r\nLocation: /api/events\r\nContent-Length: 0\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}",
        "",
    ] {
        let mut client = None;
        assert!(crate::common::eventually(|| {
            client = socket.accept().ok();
            client.is_some()
        }));
        let mut stream = client.unwrap().0;
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let mut buf = [0; 1024];
        let n = stream.read(&mut buf).unwrap();
        let request = String::from_utf8_lossy(&buf[..n]);
        assert!(request.starts_with("GET /api/health"));
        assert!(!request.contains("private") && !request.contains("Authorization"));
        assert!(!home.join("stop.json").exists());
        stream.write_all(answer.as_bytes()).unwrap();
        if answer.is_empty() {
            assert_eq!(stream.read(&mut buf).unwrap(), 0);
        }
    }
    assert!(crate::common::eventually(|| home
        .join("stop.json")
        .exists()));
    assert_eq!(fixture.0.home_file("stop.json")["instance"], "server-a");
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(socket.local_addr().is_ok());
}

#[test]
fn an_open_stream_announces_a_deliberate_stop_before_closing() {
    use std::io::{BufReader, Write};
    let yard = Yard::new();
    let served = Served::start(&yard, &[]);
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", served.port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(2)))
        .unwrap();
    write!(
        stream,
        "GET /api/stream HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
        served.port
    )
    .unwrap();
    let mut reader = BufReader::new(stream);
    assert!(super::logs::stream_until(&mut reader, "hello"));
    assert!(yard.run(&["stop"]).status.success());
    assert!(super::logs::stream_until(&mut reader, "stopped"));
}

#[test]
fn claude_posts_only_through_a_freshly_verified_local_connection() {
    let yard = Yard::new();
    let served = Served::start(&yard, &[]);
    let args = [
        "claude",
        "hook",
        "--post",
        "/api/heard",
        "--port",
        &served.port.to_string(),
    ];
    let output = yard.run_with(&args, r#"{"session":"claude1"}"#);
    let doc = crate::common::yard::document("claude-hook", &output);
    assert_eq!(doc["outcome"], "posted");
    assert_eq!(doc["answer"]["session"], "claude1");
    assert!(!doc.to_string().contains(&served.token()));
}

#[test]
fn a_late_bind_failure_reports_restored_loopback_service() {
    let fixture = Independent(Yard::new());
    let home = fixture.0.scratch.home().join(".yard");
    let port = crate::common::served::free_port();
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"pid":42,"version":"0.0.1","port":port}).to_string(),
    )
    .unwrap();
    let child = fixture.0.spawn(&[
        "serve",
        "--background",
        "--listen",
        "::1",
        "--port",
        &port.to_string(),
    ]);
    assert!(crate::common::eventually(|| home
        .join("stop.json")
        .is_file()));
    let _occupied = std::net::TcpListener::bind(("::1", port)).unwrap();
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("restored on port"));
    assert_eq!(fixture.run(&["start"], "running")["port"], port);
    assert_eq!(fixture.0.home_file("server.json")["listen"], json!([]));
}

#[test]
fn legacy_stop_names_only_the_old_process_and_cleans_up_its_own_request() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"pid":51,"version":"0.0.1","port":crate::common::served::free_port()}).to_string(),
    )
    .unwrap();
    let child = yard.spawn(&["stop"]);
    assert!(crate::common::eventually(|| home
        .join("stop.json")
        .is_file()));
    let request = yard.home_file("stop.json");
    assert_eq!(request["target"], 51);
    assert_eq!(request["replace"], true);
    drop(held);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("older"));
    assert!(!home.join("stop.json").exists());
    assert!(home.join("paused.json").exists());
}

#[test]
fn a_pending_start_cannot_be_replaced_and_a_stuck_lock_times_out() {
    let mut yard = Yard::new();
    yard.clock = yard.clock.passing();
    let home = yard.scratch.home().join(".yard");
    let _held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"pid":52,"version":VERSION}).to_string(),
    )
    .unwrap();
    for args in [vec!["start"], vec!["serve", "--join"], vec!["stop"]] {
        let output = yard.run(&args);
        assert_eq!(output.status.code(), Some(1));
        assert!(!home.join("stop.json").exists());
        assert!(String::from_utf8_lossy(&output.stdout).contains("lock"));
    }
}

#[test]
fn failure_history_is_bounded_and_a_broken_history_never_hides_the_error() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    let one = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let two = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for i in 0..22 {
        let socket = if i % 2 == 0 { &one } else { &two };
        let port = socket.local_addr().unwrap().port().to_string();
        let output = yard.run(&["serve", "--port", &port]);
        assert_eq!(output.status.code(), Some(1));
    }
    let history = yard.home_file("server-history.json");
    assert_eq!(history.as_array().unwrap().len(), 20);
    for entry in history.as_array().unwrap() {
        assert_eq!(entry.as_object().unwrap().len(), 8);
        assert_eq!(entry["category"], "bind");
        assert_eq!(entry["outcome"], "error");
        assert_eq!(entry["version"], VERSION);
        assert_eq!(entry["first"], entry["last"]);
    }
    let path = home.join("server-history.json");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let port = one.local_addr().unwrap().port().to_string();
    let output = yard.run(&["serve", "--port", &port]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("another program"));
}

#[test]
fn two_independent_homes_keep_separate_ports_and_stop_state() {
    let first = Independent(Yard::new());
    let second = Independent(Yard::new());
    let port = crate::common::served::free_port().to_string();
    first.run(&["start", "--port", &port], "running");
    let other = crate::common::served::free_port().to_string();
    let before = second.run(&["start", "--port", &other], "running");
    assert_eq!(before["port"].to_string(), other);
    assert_eq!(before["version"], VERSION);
    assert_eq!(before["url"], format!("http://127.0.0.1:{other}/"));
    first.run(&["stop"], "stopped");
    assert_eq!(second.run(&["start"], "running"), before);
    first.run(&["serve", "--background", "--join"], "stopped");
}

#[test]
fn a_failed_join_and_a_wildcard_leave_the_original_stream_open() {
    use std::io::{BufReader, Write};
    let yard = Yard::new();
    let served = Served::start(&yard, &[]);
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", served.port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(3)))
        .unwrap();
    write!(
        stream,
        "GET /api/stream HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
        served.port
    )
    .unwrap();
    let mut reader = BufReader::new(stream);
    assert!(super::logs::stream_until(&mut reader, "hello"));
    let named = yard.home_file("server.json");
    assert_eq!(
        yard.run(&["serve", "--background", "--join", "--session", "bad/name"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        yard.run(&["serve", "--background", "--replace", "--listen", "0.0.0.0"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(yard.home_file("server.json"), named);
    assert!(yard.run(&["stop"]).status.success());
    assert!(super::logs::stream_until(&mut reader, "stopped"));
}

#[test]
fn a_stop_only_affects_the_registered_instance_and_leaves_trees_intact() {
    let fixture = Independent(Yard::new());
    let dir = fixture.0.scratch.0.display().to_string();
    let port = crate::common::served::free_port().to_string();
    let args = [
        "serve",
        "--background",
        "--tree",
        &dir,
        "--port",
        &port,
        "--join",
    ];
    fixture.run(&args, "running");
    let trees = fixture.0.home_file("trees.json");
    fixture.run(&["stop"], "stopped");
    assert_eq!(fixture.0.home_file("trees.json"), trees);
    assert!(
        !loft_ports::lock::is_held(&fixture.0.scratch.home().join(".yard/server.lock")).unwrap()
    );
    fixture.run(
        &["serve", "--background", "--session", "watch", "--replace"],
        "stopped",
    );
    let served = Served::start(&fixture.0, &[]);
    assert_eq!(fixture.run(&args, "running")["port"], served.port);
}

#[test]
fn a_stopped_claude_session_needs_a_new_main_startup_to_resume() {
    let yard = Yard::opted_in();
    let startup = |id: &str, source: &str| {
        let value = json!({"session_id":id,"cwd":yard.scratch.0,"source":source,"hook_event_name":"SessionStart"});
        assert!(
            yard.run_with(&["claude", "hook"], &value.to_string())
                .status
                .success()
        );
    };
    startup("parent", "startup");
    assert!(yard.run(&["stop"]).status.success());
    let paused = yard.scratch.home().join(".yard/paused.json");
    startup("parent", "startup");
    startup("continued", "clear");
    startup("old", "resume");
    assert!(paused.exists());
    startup("fresh", "startup");
    assert!(!paused.exists());
}

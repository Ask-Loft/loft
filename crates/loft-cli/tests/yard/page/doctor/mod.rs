//! Read-only diagnosis in isolated homes, including where no adapter can run.
mod activation;
mod evidence;
mod legacy;
mod tools;
mod unposted;
use std::fs;
use std::process::Command;

use loft_ports::lock;
use serde_json::{Value, json};
use software_plant::{Clock, GitScenario};

use crate::common::served::{Served, free_port};
use crate::common::yard::{Yard, document};
use crate::common::{EPOCH, Scratch, stderr, stdout};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn doctor(scratch: &Scratch, port: u16) -> Command {
    let git = GitScenario::clean_on("main").launcher("loft", &format!("loft {VERSION}"));
    let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
    command.args(["yard", "doctor", "--port", &port.to_string()]);
    command
}

fn report(mut command: Command, fault: bool) -> Value {
    let output = command.args(["--format", "json"]).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(i32::from(fault)),
        "{} {}",
        stdout(&output),
        stderr(&output)
    );
    let doc = document("doctor", &output);
    assert_eq!(doc["outcome"], if fault { "failed" } else { "checked" });
    doc
}

/// The doctor's report in `yard`'s tree, of the session `session` where one is named.
fn doctored(yard: &Yard, session: Option<&str>, fault: bool) -> Value {
    let mut command = doctor(&yard.scratch, free_port());
    if let Some(session) = session {
        command.args(["--session", session]);
    }
    report(command, fault)
}

fn check<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["check"] == name)
        .unwrap_or_else(|| panic!("missing {name} in {doc}"))
}

#[test]
fn an_idle_home_outside_a_repository_needs_neither_a_worker_nor_a_server() {
    let scratch = Scratch::empty();
    let port = free_port();
    let home = scratch.home().join(".yard");
    let doc = report(doctor(&scratch, port), false);
    assert_eq!(check(&doc, "server")["state"], "absent");
    assert_eq!(check(&doc, "codex-workers")["state"], "idle");
    assert_eq!(check(&doc, "codex-hooks")["state"], "unknown");
    assert!(check(&doc, "codex-hooks").to_string().contains("/hooks"));
    assert!(check(&doc, "loft").to_string().contains(VERSION));
    assert!(
        check(&doc, "server")
            .to_string()
            .contains(&port.to_string())
    );
    assert!(doc.to_string().contains(home.to_str().unwrap()));
    assert!(!home.exists());
}

#[test]
fn doctor_checks_the_registered_server_and_distinguishes_worker_locks_from_heartbeats() {
    let yard = Yard::new();
    let served = Served::start(&yard, &[]);
    let home = yard.scratch.home().join(".yard");
    let _worker = lock::lock(&home.join("codex/test/worker.lock")).unwrap();
    fs::write(
        home.join("sessions.json"),
        json!({
            "codex~test":"2025-12-31T23:59:00Z",
            "private-session":"2026-01-01T00:00:00Z"
        })
        .to_string(),
    )
    .unwrap();
    let doc = report(doctor(&yard.scratch, free_port()), false);
    let health = check(&doc, "server");
    assert_eq!(health["state"], "healthy");
    assert!(health.to_string().contains(&served.port.to_string()));
    assert_eq!(check(&doc, "codex-workers")["state"], "running");
    assert_eq!(check(&doc, "codex-heartbeats")["state"], "stale");
    assert_eq!(check(&doc, "claude-heartbeats")["state"], "recent");
    assert!(!doc.to_string().contains("private-session"));
    assert!(
        !doc.to_string()
            .contains(fs::read_to_string(home.join("token")).unwrap().trim())
    );
    assert_eq!(served.get("/api/version").status, 200);
}

#[test]
fn a_deliberate_stop_explains_how_to_resume_without_changing_the_stop() {
    let yard = Yard::new();
    let home = yard.scratch.home().join(".yard");
    assert!(yard.run(&["stop"]).status.success());
    let paused = fs::read(home.join("paused.json")).unwrap();
    let port = free_port();
    let doc = report(doctor(&yard.scratch, port), false);
    assert_eq!(check(&doc, "server")["state"], "stopped");
    assert!(doc.to_string().contains("loft yard start"));
    let text = doctor(&yard.scratch, port).output().unwrap();
    assert!(text.status.success());
    assert!(stdout(&text).contains("loft yard start"));
    assert_eq!(fs::read(home.join("paused.json")).unwrap(), paused);
    assert!(!lock::is_held(&home.join("server.lock")).unwrap());
}
#[test]
fn doctor_reports_pending_and_stale_registrations_without_taking_over() {
    let scratch = Scratch::empty();
    let port = free_port();
    let home = scratch.home().join(".yard");
    let held = lock::lock(&home.join("server.lock")).unwrap();
    let path = home.join("server.json");
    fs::write(&path, json!({"version":VERSION,"pid":42}).to_string()).unwrap();
    let pending = report(doctor(&scratch, port), false);
    assert_eq!(check(&pending, "server")["state"], "starting");
    let record = json!({"version":VERSION,"instance":"private-id","port":port});
    fs::write(&path, record.to_string()).unwrap();
    fs::write(home.join("token"), "private-token").unwrap();
    let stalled = report(doctor(&scratch, port), true);
    assert_eq!(check(&stalled, "server")["state"], "unresponsive");
    assert!(!stalled.to_string().contains("private-"));
    drop(held);
    let stale = report(doctor(&scratch, port), false);
    assert_eq!(check(&stale, "server")["state"], "stale");
    assert!(!home.join("stop.json").exists());
    assert_eq!(fs::read_to_string(path).unwrap(), record.to_string());
}

#[test]
fn an_unrelated_listener_is_a_fault_and_does_not_receive_a_request_to_start_or_stop() {
    let scratch = Scratch::empty();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let doc = report(doctor(&scratch, port), true);
    assert_eq!(check(&doc, "server")["state"], "occupied");
    assert!(!scratch.home().join(".yard").exists());
    assert!(listener.local_addr().is_ok());

    let home = scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("server.json"), "PRIVATE").unwrap();
    let doc = report(doctor(&scratch, port), true);
    assert_eq!(check(&doc, "registration")["state"], "unknown");
    assert_eq!(check(&doc, "server")["state"], "occupied");
    assert!(!doc.to_string().contains("PRIVATE"));
}

#[test]
fn unsafe_saved_addresses_and_corrupt_evidence_do_not_hide_independent_checks() {
    let scratch = Scratch::empty();
    let home = scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("sessions.json"), "PRIVATE PROMPT").unwrap();
    fs::write(home.join("server-history.json"),r#"[{"first":3,"last":3,"port":4321,"count":1,"version":"PRIVATE LOG","category":"bind","outcome":"error","operation":"start"}]"#).unwrap();
    let port = free_port();
    fs::write(
        home.join("server.json"),
        json!({"version":"2.2.1","port":port,"listen":["10.1.2.3","::ffff:0.0.0.0"]}).to_string(),
    )
    .unwrap();
    let doc = report(doctor(&scratch, port), true);
    assert_eq!(check(&doc, "codex-heartbeats")["state"], "unknown");
    let text = doc.to_string();
    for word in ["wildcard", "loopback", "10.1.2.3", "reach", "update"] {
        assert!(text.to_lowercase().contains(word), "{doc}");
    }
    assert!(!text.contains("PRIVATE"));
}

#[test]
fn doctor_reports_a_current_failure_and_the_recovery_that_clears_it() {
    let yard = Yard::new();
    let (busy, port) = crate::common::served::occupied_port();
    let args = ["start", "--port", &port.to_string()];
    assert!(!yard.run(&args).status.success());
    drop(busy);
    let doc = report(doctor(&yard.scratch, port), true);
    assert!(check(&doc, "history").to_string().contains("bind"));
    assert!(yard.run(&args).status.success());
    let recovered = report(doctor(&yard.scratch, port), false);
    assert!(yard.run(&["stop"]).status.success());
    assert_eq!(check(&recovered, "server")["state"], "healthy");
    assert!(recovered.to_string().contains("bind"));
}

#[test]
fn setup_and_doctor_agree_on_the_path_version_and_doctor_separates_host_settings() {
    let scratch = Scratch::empty();
    let home = scratch.home();
    let root = home.join(".claude");
    let install = root.join("plugins/cache/first/loft/v1");
    fs::create_dir_all(install.join("hooks")).unwrap();
    fs::write(install.join("hooks/hooks.json"), r#"{"hooks":{}}"#).unwrap();
    fs::write(
        root.join("plugins/installed_plugins.json"),
        json!({
            "plugins":{"loft@first":[{"scope":"user","version":"2.2.1","installPath":install}]}
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        root.join("settings.json"),
        json!({"disableAllHooks":true,"enabledPlugins":{"loft@first":true}}).to_string(),
    )
    .unwrap();
    let codex = home.join(".codex");
    let cache = codex.join("plugins/cache/second/loft/local");
    fs::create_dir_all(&cache).unwrap();
    fs::write(
        cache.join("plugin.json"),
        json!({"name":"loft","version":VERSION,"hooks":"./hooks/hooks.json"}).to_string(),
    )
    .unwrap();
    fs::write(
        codex.join("config.toml"),
        "[features]\nhooks = false\n[plugins.\"loft@second\"]\nenabled = false\n",
    )
    .unwrap();
    let git = GitScenario::clean_on("main").launcher("loft", "loft 2.2.1");
    let mut command = scratch.command(Some(&git), &Clock::fixed(EPOCH));
    command.args(["yard", "doctor", "--port", &free_port().to_string()]);
    let output = command.args(["--format", "json"]).output().unwrap();
    let doc = document("doctor", &output);
    assert!(check(&doc, "path").to_string().contains("2.2.1"));
    assert!(doc.to_string().contains("loft@first"));
    assert!(doc.to_string().contains("loft@second"));
    assert!(doc.to_string().contains("disableAllHooks"));
    assert_eq!(check(&doc, "codex-hooks-setting")["state"], "disabled");
    assert!(doc.to_string().contains("disabled"));
    assert!(doc.to_string().contains("mismatch"));
}

#[cfg(unix)]
mod hooks {
    use super::{Scratch, Value, check, doctor, free_port, json, report};
    use software_plant::codex::{CodexAppServer, Scenario};

    fn inventory(scenario: Scenario, fault: bool) -> (Value, Vec<Value>) {
        let scratch = Scratch::empty();
        let server = CodexAppServer::start(scenario);
        let mut command = doctor(&scratch, free_port());
        command.arg("--app-server-socket").arg(server.path());
        let doc = report(command, fault);
        let requests = server.requests();
        assert!(requests.iter().all(|row| matches!(
            row["method"].as_str(),
            Some("initialize" | "initialized" | "hooks/list")
        )));
        (doc, requests)
    }

    fn entry(source: &str, enabled: bool, trust: &str) -> Value {
        json!({"pluginId":source,"source":"plugin","eventName":"sessionStart","enabled":enabled,
            "trustStatus":trust,"command":"PRIVATE HOOK COMMAND","handlerType":"command"})
    }

    #[test]
    fn modified_hooks_are_reported_by_source_even_when_no_hook_or_worker_ran() {
        let (doc, requests) = inventory(
            Scenario {
                hooks: vec![
                    entry("loft@first", true, "trusted"),
                    entry("loft@first", true, "managed"),
                    entry("loft@second", true, "modified"),
                    entry("loft@second", true, "untrusted"),
                    entry("another@private", true, "modified"),
                ],
                ..Scenario::default()
            },
            true,
        );
        let request = requests
            .iter()
            .find(|row| row["method"] == "hooks/list")
            .unwrap();
        assert_eq!(request["params"]["cwds"].as_array().unwrap().len(), 1);
        let rows: Vec<_> = doc["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["check"] == "codex-hooks")
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["state"], "enabled");
        assert!(
            rows[0]["detail"]
                .as_str()
                .unwrap()
                .contains("1 managed, 1 trusted")
        );
        assert_eq!(rows[1]["state"], "review");
        assert!(
            rows[1]["detail"]
                .as_str()
                .unwrap()
                .contains("1 untrusted, 1 modified")
        );
        let text = doc.to_string();
        for word in [
            "loft@first",
            "trusted",
            "managed",
            "loft@second",
            "modified",
            "untrusted",
            "/hooks",
            "new session",
        ] {
            assert!(text.contains(word), "{doc}");
        }
        assert!(!text.contains("PRIVATE"));
        assert!(!text.contains("another@private"));
        assert_eq!(check(&doc, "codex-workers")["state"], "idle");
    }

    #[test]
    fn disabled_and_missing_hooks_are_distinct_and_neither_requires_approval() {
        let (doc, _) = inventory(
            Scenario {
                hooks: vec![entry("loft@first", false, "modified")],
                ..Scenario::default()
            },
            false,
        );
        assert!(doc.to_string().contains("disabled"));
        assert!(!doc.to_string().contains("/hooks"));
        let (doc, _) = inventory(Scenario::default(), false);
        assert_eq!(check(&doc, "codex-hooks")["state"], "missing");
    }

    #[test]
    fn disabled_hooks_with_unknown_approval_stay_disabled() {
        let (doc, _) = inventory(
            Scenario {
                hooks: vec![entry("loft@first", false, "future")],
                ..Scenario::default()
            },
            false,
        );
        assert_eq!(check(&doc, "codex-hooks")["state"], "disabled");
        assert!(!doc.to_string().contains("/hooks"));
    }

    #[test]
    fn a_silent_or_unsupported_inventory_does_not_infer_trust_from_a_missing_worker() {
        for scenario in [
            Scenario {
                silent: true,
                ..Scenario::default()
            },
            Scenario {
                refuse_methods: vec!["hooks/list".into()],
                ..Scenario::default()
            },
        ] {
            let (doc, _) = inventory(scenario, false);
            let row = check(&doc, "codex-hooks");
            assert_eq!(row["state"], "unknown");
            assert!(row.to_string().contains("/hooks"));
        }
    }
}

#[test]
fn an_unreadable_token_leaves_health_unknown_without_disclosing_evidence() {
    let scratch = Scratch::empty();
    let port = free_port();
    let home = scratch.home().join(".yard");
    let _guard = lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"instance":"private-id","port":port}).to_string(),
    )
    .unwrap();
    fs::create_dir(home.join("token")).unwrap();
    let doc = report(doctor(&scratch, port), false);
    assert_eq!(check(&doc, "server")["state"], "unknown");
    assert_eq!(check(&doc, "server-lock")["state"], "held");
}

#[test]
fn a_different_http_service_on_a_registered_port_never_receives_the_token() {
    use std::io::{Read as _, Write as _};
    let scratch = Scratch::empty();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let home = scratch.home().join(".yard");
    let _guard = lock::lock(&home.join("server.lock")).unwrap();
    fs::write(
        home.join("server.json"),
        json!({"version":VERSION,"instance":"private-id","port":port}).to_string(),
    )
    .unwrap();
    fs::write(home.join("token"), "private-token").unwrap();
    let responder = std::thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        let mut bytes = [0; 1024];
        let n = peer.read(&mut bytes).unwrap();
        assert!(!String::from_utf8_lossy(&bytes[..n]).contains("private"));
        peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
            .unwrap();
    });
    let doc = report(doctor(&scratch, port), true);
    responder.join().unwrap();
    assert_eq!(check(&doc, "server")["state"], "occupied");
}

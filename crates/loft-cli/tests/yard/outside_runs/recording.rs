//! How the requests are recorded: posted to the page server that runs, or, with none running,
//! as it records them under its lock.

use std::fs;
use std::io;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Output;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::listener::{Expect, Listener, TOKEN};
use super::{T1, counts, input, request, reviewing, run_of, stage_key, totals, usage, usage_under};
use crate::common::served::Served;
use crate::common::stderr;
use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::planned;

fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

/// The page server's lock, as a process that names no page server holds it.
fn lock_of(yard: &Yard) -> PathBuf {
    let home = yard.scratch.home().join(".yard");
    let _ = std::fs::remove_file(home.join("server.json"));
    home.join("server.lock")
}

#[test]
fn with_a_page_server_running_the_requests_are_posted_to_it() {
    let yard = reviewing();
    let server = served(&yard);
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(7, 0, 0, 1))]);
    let (output, result) = usage(&yard, &run);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(result["recorded"], "posted");
    assert!(
        totals(&yard).contains("tokens:\n  input: 7\n"),
        "{}",
        totals(&yard)
    );
    drop(server);
}

#[test]
fn a_review_of_an_assembly_s_build_counts_toward_its_own_task_though_done_with_or_without_a_page_server()
 {
    for with_server in [true, false] {
        let yard = planned(Yard::with_spec());
        let review = |state: &str| {
            json!([{"id": "r1", "kind": "task", "stage": "build", "title": "Codex review",
                    "type": "review", "state": state,
                    "assignee": {"host": "codex", "session": "t1"}}])
            .to_string()
        };
        for state in ["active", "done"] {
            let written = yard.write("s1", &review(state), &[]);
            assert_eq!(written["outcome"], "written", "{written}");
        }
        let server = with_server.then(|| served(&yard));
        let run = run_of("r1", &[request("e1", "gpt-astra", &counts(7, 0, 0, 1))]);
        let (output, _) = usage(&yard, &run);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let read = yard.read("s1", &[]);
        let key = |id: &str| block(&read, id)["key"].as_str().unwrap().to_owned();
        let branch = read["branch"].as_str().unwrap();
        let file = format!("tokens/{T1}.yaml");
        let text = fs::read_to_string(yard.live(branch).join(&file))
            .or_else(|_| fs::read_to_string(yard.folder(branch).join(&file)))
            .unwrap();
        for (kind, id) in [("stage", "build"), ("task", "r1")] {
            let counted = format!("  - {kind}: {}\n    input: 7\n", key(id));
            assert!(text.contains(&counted), "{with_server}: {text}");
        }
        drop(server);
    }
}

#[test]
fn without_a_page_server_the_totals_are_those_the_page_server_would_count() {
    let run = run_of(
        "r1",
        &[
            request("e1", "gpt-astra", &counts(10, 20, 30, 3)),
            request("e2", "gpt-luna", &json!({ "input": 1, "output": 4 })),
        ],
    );
    let written = reviewing();
    usage(&written, &run);
    let posted = reviewing();
    let server = served(&posted);
    usage(&posted, &run);
    drop(server);
    let stage = (stage_key(&written), stage_key(&posted));
    assert_eq!(
        totals(&written),
        totals(&posted).replace(&stage.1, &stage.0)
    );
}

#[test]
fn a_page_server_started_afterwards_counts_no_request_of_the_run_again() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "gpt-astra", &counts(10, 0, 0, 1))]);
    usage(&yard, &run);
    let server = served(&yard);
    let (_, result) = usage(&yard, &run);
    assert_eq!(result["recorded"], "posted");
    assert_eq!(result["counted"], 0, "{result}");
    let more = run_of("r1", &[request("e2", "gpt-astra", &counts(5, 0, 0, 1))]);
    usage(&yard, &more);
    drop(server);
    assert!(
        totals(&yard).contains("tokens:\n  input: 15\n"),
        "{}",
        totals(&yard)
    );
}

#[test]
fn a_second_recorder_records_once_the_one_holding_the_lock_frees_it() {
    let yard = reviewing();
    let held = loft_ports::lock::lock(&lock_of(&yard)).unwrap();
    records_after_release(&yard, held);
}

fn records_after_release(yard: &Yard, held: loft_ports::lock::Locked) {
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let child = yard.spawn(&["usage", "--input", &input(yard, &run)]);
    thread::sleep(Duration::from_millis(300));
    drop(held);
    let output = child.wait_with_output().unwrap();
    written(yard, &output);
}

#[test]
fn a_recorder_that_cannot_take_the_lock_within_ten_seconds_says_it_is_held() {
    let yard = reviewing();
    let held = loft_ports::lock::lock(&lock_of(&yard)).unwrap();
    assert_lock_timeout(&yard);
    drop(held);
}

#[test]
fn a_recorder_waits_out_the_lock_after_the_page_server_stops_listening() {
    let yard = reviewing();
    drop(served(&yard));
    let home = yard.scratch.home().join(".yard");
    assert!(home.join("server.json").is_file());
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    assert!(!assert_lock_timeout(&yard).contains("loft yard serve"));
    records_after_release(&yard, held);
}

#[test]
fn a_recorder_waits_after_an_older_server_with_an_instance_and_token_stops_listening() {
    let yard = reviewing();
    drop(served(&yard));
    let home = yard.scratch.home().join(".yard");
    let mut named = yard.home_file("server.json");
    assert!(named["instance"].is_string());
    assert!(home.join("token").is_file());
    named["version"] = json!(OLD);
    fs::write(home.join("server.json"), named.to_string()).unwrap();
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    assert!(assert_lock_timeout(&yard).contains("loft yard serve"));
    records_after_release(&yard, held);
}

#[test]
fn a_recorder_waits_when_nothing_listens_on_a_legacy_servers_port() {
    let yard = reviewing();
    // The client end of a loopback connection owns a port without listening on it.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let named = json!({"version": OLD, "port": client.local_addr().unwrap().port()});
    fs::write(
        yard.scratch.home().join(".yard/server.json"),
        named.to_string(),
    )
    .unwrap();
    let held = loft_ports::lock::lock(&yard.scratch.home().join(".yard/server.lock")).unwrap();
    assert!(assert_lock_timeout(&yard).contains("loft yard serve"));
    records_after_release(&yard, held);
}

#[test]
fn a_current_registration_without_a_token_waits_without_contacting_the_listener() {
    let yard = reviewing();
    let home = yard.scratch.home().join(".yard");
    let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    other.set_nonblocking(true).unwrap();
    let port = other.local_addr().unwrap().port();
    let named = json!({"port": port, "version": CURRENT, "instance": "registered"});
    fs::write(home.join("server.json"), named.to_string()).unwrap();
    assert!(!home.join("token").exists());
    assert!(!assert_lock_timeout(&yard).contains("loft yard serve"));
    assert_eq!(
        other.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    records_after_release(&yard, held);
}

fn assert_lock_timeout(yard: &Yard) -> String {
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    let (output, result) = usage_under(yard, &run, &[("LOFT_CLOCK", "passing")]);
    assert_eq!(output.status.code(), Some(1), "{result}");
    assert_eq!(result["errors"][0]["kind"], "page-server", "{result}");
    let message = result["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("lock is held"), "{result}");
    message.to_owned()
}

/// Records `e1` with one count, then `e1` again with another, which the page server rejects
/// as an event id used before with another payload; gives the second result.
fn rejected(yard: &Yard) -> Value {
    usage(
        yard,
        &run_of("r1", &[request("e1", "m", &counts(1, 0, 0, 1))]),
    );
    let both = [
        request("e1", "m", &counts(9, 0, 0, 1)),
        request("e2", "m", &counts(2, 0, 0, 1)),
    ];
    let (output, result) = usage(yard, &run_of("r1", &both));
    assert_eq!(output.status.code(), Some(1), "{result}");
    result
}

/// Asserts that `result` is the partial result of [`rejected`]: one request counted, and `e1`
/// named as not kept.
fn partial(result: &Value) {
    assert_eq!(result["outcome"], "partial", "{result}");
    assert_eq!(result["counted"], 1, "{result}");
    assert!(
        result["errors"].to_string().contains("`e1` was not kept"),
        "{result}"
    );
}

#[test]
fn a_request_kept_in_part_is_named_with_the_number_counted_without_a_page_server() {
    partial(&rejected(&reviewing()));
}

#[test]
fn a_request_the_page_server_rejects_is_named_with_the_number_counted() {
    let yard = reviewing();
    let server = served(&yard);
    let result = rejected(&yard);
    drop(server);
    partial(&result);
}

const OLD: &str = "0.0.1";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn waits_for_lock(version: &str, instance: Option<&str>, token: Option<&str>, listener: Listener) {
    let yard = reviewing();
    let output = listener.record(&yard, version, instance, token, Expect::Retry);
    written(&yard, &output);
}

fn written(yard: &Yard, output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", stderr(output));
    let result = document("usage", output);
    assert_eq!(result["recorded"], "written");
    assert_eq!(result["counted"], 1);
    assert!(totals(yard).contains("tokens:\n  input: 3\n"));
}

#[test]
fn a_recorder_writes_when_the_lock_is_released_during_a_matching_public_probe() {
    for (instance, server) in [
        (None, Listener::Version(OLD)),
        (
            Some("running"),
            Listener::PublicHealth {
                version: OLD,
                instance: "running",
            },
        ),
    ] {
        let yard = reviewing();
        let output = server.record(&yard, OLD, instance, None, Expect::ReleaseBeforeReply);
        written(&yard, &output);
    }
}

#[test]
fn a_recorder_waits_when_another_instance_reuses_a_current_servers_port() {
    waits_for_lock(
        CURRENT,
        Some("stopped"),
        Some(TOKEN),
        Listener::Health {
            version: CURRENT,
            instance: "other",
        },
    );
}

#[test]
fn a_recorder_waits_when_another_instance_reuses_an_older_servers_port() {
    waits_for_lock(
        OLD,
        Some("stopped"),
        Some(TOKEN),
        Listener::Health {
            version: OLD,
            instance: "other",
        },
    );
}

#[test]
fn a_recorder_waits_when_another_version_answers_on_a_legacy_servers_port() {
    waits_for_lock(OLD, None, Some(TOKEN), Listener::Version("0.0.2"));
}

#[test]
fn without_a_token_an_older_registration_waits_when_the_instance_or_version_differs() {
    for (version, instance) in [(OLD, "other"), ("0.0.2", "stopped")] {
        waits_for_lock(
            OLD,
            Some("stopped"),
            None,
            Listener::PublicHealth { version, instance },
        );
    }
}

#[test]
fn repeating_the_instance_and_version_without_proof_never_authorizes_a_post() {
    for version in [CURRENT, OLD] {
        let listener = Listener::NoProof {
            version,
            instance: "registered",
        };
        waits_for_lock(version, Some("registered"), Some(TOKEN), listener);
    }
}

#[test]
fn a_failed_proof_or_an_unavailable_server_never_falls_back_to_the_public_version() {
    let server = Listener::Health {
        version: OLD,
        instance: "registered",
    };
    waits_for_lock(OLD, Some("registered"), Some("wrong-token"), server);
    waits_for_lock(OLD, Some("registered"), Some(TOKEN), Listener::Unavailable);
}

#[test]
fn a_page_server_of_an_older_loft_is_refused_before_anything_is_posted_to_it() {
    for (instance, server) in [
        (None, Listener::Version(OLD)),
        (
            Some("running"),
            Listener::Health {
                version: OLD,
                instance: "running",
            },
        ),
    ] {
        let yard = reviewing();
        let output = server.record(&yard, OLD, instance, Some(TOKEN), Expect::Refusal);
        super::assert_refusal(&yard, &output, "page-server", "restart");
    }
}

#[test]
fn a_matching_older_server_is_refused_at_once_without_a_usable_token() {
    let tokens: [Option<&[u8]>; 5] = [None, Some(b""), Some(b"  "), Some(b"\xff"), Some(b"a\nb")];
    for contents in tokens {
        let yard = reviewing();
        let token = yard.scratch.home().join(".yard/token");
        assert!(!token.exists());
        if let Some(bytes) = contents {
            fs::write(token, bytes).unwrap();
        }
        refused_by_public_health(&yard);
    }
}

#[test]
fn a_matching_older_server_is_refused_when_the_token_file_cannot_be_read() {
    let yard = reviewing();
    fs::create_dir(yard.scratch.home().join(".yard/token")).unwrap();
    refused_by_public_health(&yard);
}

fn refused_by_public_health(yard: &Yard) {
    let server = Listener::PublicHealth {
        version: OLD,
        instance: "running",
    };
    let output = server.record(yard, OLD, Some("running"), None, Expect::Refusal);
    super::assert_refusal(yard, &output, "page-server", "restart");
}

#[test]
fn a_post_the_page_server_does_not_take_is_named_at_once_and_not_posted_again() {
    let yard = reviewing();
    let server = served(&yard);
    // A model name past the page server's limit on a body, which it does not take.
    let mut huge = request("e1", "m", &counts(3, 0, 0, 1));
    huge["model"] = json!("m".repeat(9 << 20));
    let (output, result) = usage(&yard, &run_of("r1", &[huge]));
    drop(server);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(result["errors"][0]["kind"], "page-server", "{result}");
    assert!(
        !result["errors"].to_string().contains("lock is held"),
        "{result}"
    );
}

#[test]
fn a_turn_the_page_server_rejects_leaves_the_run_recorded_and_says_so() {
    let yard = reviewing();
    let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
    usage(&yard, &run);
    // The same requests with a span of their own: the same turn ids, with other times.
    let mut spanned = run.clone();
    spanned["started"] = json!("2026-01-01T09:00:00Z");
    let (output, result) = usage(&yard, &spanned);
    assert_eq!(output.status.code(), Some(0), "{result}");
    assert_eq!(result["outcome"], "recorded");
    assert!(
        result["warnings"].to_string().contains("turn.start"),
        "{result}"
    );
}

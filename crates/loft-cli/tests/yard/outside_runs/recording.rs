//! How the requests are recorded: posted to the page server that runs, or, with none running,
//! as it records them under its lock.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Output};
use std::thread;
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use serde_json::{Value, json};

use super::{counts, input, request, reviewing, run_of, stage_key, totals, usage, usage_under};
use crate::common::served::Served;
use crate::common::yard::{Yard, document};
use crate::common::{eventually, stderr};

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
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let result = document("usage", &output);
    assert_eq!(result["recorded"], "written");
    assert_eq!(result["counted"], 1);
    assert!(
        totals(yard).contains("tokens:\n  input: 3\n"),
        "{}",
        totals(yard)
    );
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
const TOKEN: &str = "private-token";

/// The only probe the listener on the registered port expects.
enum Listener<'a> {
    Version(&'a str),
    Health { version: &'a str, instance: &'a str },
    Unavailable,
}

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Retry,
    Refusal,
}

impl Listener<'_> {
    fn answer(&self, request: &str) -> (&'static str, Value) {
        if let Self::Version(version) = self {
            assert!(request.starts_with("GET /api/version "));
            return ("200 OK", json!({"loft": version, "protocol": 4}));
        }
        assert!(request.starts_with("GET /api/health "));
        let Self::Health { version, instance } = self else {
            return ("503 Service Unavailable", Value::Null);
        };
        let challenge = request
            .lines()
            .find_map(|line| line.strip_prefix("Yard-Challenge: "))
            .unwrap();
        let mut proof = Hmac::<sha2::Sha256>::new_from_slice(TOKEN.as_bytes()).unwrap();
        proof.update(format!("yard-health-v1\0{instance}\0{challenge}").as_bytes());
        let proof = format!("{:x}", proof.finalize().into_bytes());
        (
            "200 OK",
            json!({"instance": instance, "version": version, "proof": proof}),
        )
    }

    /// Keep the lock through the first response so a registration recheck still
    /// sees it held. For a stale registration, release it during the retry.
    fn record(
        self,
        yard: &Yard,
        registered: &str,
        instance: Option<&str>,
        token: Option<&str>,
        expect: Expect,
    ) -> Output {
        let home = yard.scratch.home().join(".yard");
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let held = loft_ports::lock::lock(&home.join("server.lock")).unwrap();
        let mut named = json!({"version": registered, "port": socket.local_addr().unwrap().port()});
        if let Some(id) = instance {
            named["instance"] = json!(id);
        }
        fs::write(home.join("server.json"), named.to_string()).unwrap();
        if let Some(token) = token {
            fs::write(home.join("token"), token).unwrap();
        }
        let run = run_of("r1", &[request("e1", "m", &counts(3, 0, 0, 1))]);
        let started = Instant::now();
        let mut child = yard.spawn_with(
            &["usage", "--input", &input(yard, &run)],
            &[("LOFT_CLOCK", "passing")],
        );
        assert!(self.probe(&socket, &mut child, || {}));
        if expect == Expect::Retry {
            assert!(self.probe(&socket, &mut child, || drop(held)));
        }
        // The first valid answer must suffice unless the probe could have
        // expired while the fixture was descheduled. Inspect queued retries too.
        let could_expire = started.elapsed() >= Duration::from_secs(1);
        while self.probe(&socket, &mut child, || {}) {
            assert!(
                expect == Expect::Retry || could_expire,
                "probed a matching older server again"
            );
        }
        child.wait_with_output().unwrap()
    }

    fn probe(&self, socket: &TcpListener, child: &mut Child, before_reply: impl FnOnce()) -> bool {
        let mut peer = None;
        assert!(eventually(|| {
            let exited = child.try_wait().unwrap().is_some();
            peer = match socket.accept() {
                Ok(pair) => Some(pair),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
                Err(e) => panic!("accept: {e}"),
            };
            peer.is_some() || exited
        }));
        let Some((mut stream, _)) = peer else {
            return false;
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut request = String::new();
        let mut reader = BufReader::new(&stream);
        while !request.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut request).unwrap(), 0);
        }
        assert!(!request.contains(TOKEN) && !request.contains("Authorization"));
        assert!(!request.contains("wrong-token"));
        assert_eq!(reader.buffer(), b"");
        let (status, reply) = self.answer(&request);
        let reply = reply.to_string();
        before_reply();
        let response = write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{reply}",
            reply.len()
        );
        match response.and_then(|()| stream.read(&mut [0])) {
            Ok(n) => assert_eq!(n, 0, "data after probe"),
            Err(error) => assert!(matches!(
                error.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            )),
        }
        true
    }
}

fn waits_for_lock(version: &str, instance: Option<&str>, token: Option<&str>, listener: Listener) {
    let yard = reviewing();
    let output = listener.record(&yard, version, instance, token, Expect::Retry);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let result = document("usage", &output);
    assert_eq!(result["recorded"], "written");
    assert_eq!(result["counted"], 1);
    assert!(totals(&yard).contains("tokens:\n  input: 3\n"));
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
fn without_a_token_an_older_registration_waits_when_another_version_answers() {
    waits_for_lock(OLD, Some("stopped"), None, Listener::Version("0.0.2"));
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
fn a_matching_older_server_is_refused_at_once_with_a_missing_or_unreadable_token() {
    for unreadable in [false, true] {
        let yard = reviewing();
        let token = yard.scratch.home().join(".yard/token");
        assert!(!token.exists());
        if unreadable {
            fs::create_dir(token).unwrap();
        }
        let output =
            Listener::Version(OLD).record(&yard, OLD, Some("running"), None, Expect::Refusal);
        super::assert_refusal(&yard, &output, "page-server", "restart");
    }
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

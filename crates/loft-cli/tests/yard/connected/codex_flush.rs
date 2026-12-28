//! The Codex Yard worker flushes the outbox in the background: at each beat where an entry for an
//! address it has a token for waits, it runs `loft yard flush` as a child, with the address and
//! the token Codex gave it or those of a kept sign-in, and its heartbeat and its delivery of
//! events go on while the flush runs.

use std::fs;
use std::time::Duration;

use serde_json::Value;
use software_plant::YardServer;
use software_plant::yard_server::{Behavior, TOKEN};

use crate::common::remote::signed_in::real_now;
use crate::common::served::{Served, free_port};
use crate::common::within;
use crate::common::yard::Yard;
use crate::yard::codex::{Worker, event, hook};
use crate::yard::connected::mode::{
    STAGE_BATCH, connected, entries, flush, keys, later_after, readdress, write,
};
use crate::yard::connected::sign_in::{self, batches, bearers, covered, kept_token};

/// Starts `yard codex watch` on the hook `input` against the page server at `port`, with
/// `variables` in its environment, as Codex gives its hooks theirs.
fn worker<'a>(
    yard: &'a Yard,
    input: &Value,
    port: u16,
    variables: &[(&'static str, String)],
) -> Worker<'a> {
    let path = yard.scratch.home().join("watch-flush.json");
    fs::write(&path, input.to_string()).unwrap();
    let process = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .envs(variables.iter().cloned())
        .args(["yard", "codex", "watch", "--input", path.to_str().unwrap()])
        .args(["--port", &port.to_string(), "--format", "json"])
        .spawn()
        .unwrap();
    Worker::new(process, yard, input.clone())
}

#[test]
fn the_worker_flushes_at_its_first_beat_with_the_address_and_the_token_codex_gives_it() {
    let yard = Yard::new();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    write(&yard, STAGE_BATCH, &variables);
    let input = event(&yard, "SessionStart");
    let _running = worker(&yard, &input, free_port(), &variables);
    assert!(within(Duration::from_secs(5), || !server
        .records()
        .is_empty()));
    let bearer = format!("Bearer {TOKEN}");
    assert_eq!(
        server.requests()[0].header("Authorization"),
        Some(bearer.as_str())
    );
    assert!(within(Duration::from_secs(2), || entries(&yard).is_empty()));
}

#[test]
fn an_entry_written_after_the_worker_started_is_flushed_at_its_next_beat() {
    // The worker starts before any write opens Yard Log, so the person has turned Yard Client on.
    let yard = Yard::opted_in();
    let server = YardServer::accepting();
    let variables = connected(&server.url());
    let input = event(&yard, "SessionStart");
    let _running = worker(&yard, &input, free_port(), &variables);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(server.requests().len(), 0);
    write(&yard, STAGE_BATCH, &variables);
    assert!(within(Duration::from_secs(8), || !server
        .records()
        .is_empty()));
}

#[test]
fn a_worker_started_before_the_person_signed_in_flushes_with_the_sign_in_s_token_once_it_is_kept() {
    let yard = Yard::new();
    let remote = sign_in::before(Behavior::Accepting);
    sign_in::waiting(&yard, &remote, 1);
    let input = event(&yard, "SessionStart");
    let _running = worker(&yard, &input, free_port(), &[]);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(batches(&remote), 0);
    covered(&yard, &[&remote], 3600);
    assert!(within(Duration::from_secs(8), || batches(&remote) > 0));
    assert_eq!(bearers(&remote), [kept_token(&yard, &remote)]);
    assert!(within(Duration::from_secs(2), || entries(&yard).is_empty()));
}

#[test]
fn a_worker_flushes_at_a_beat_with_no_git_left_to_run() {
    let yard = Yard::new();
    let remote = sign_in::before(Behavior::Accepting);
    sign_in::waiting(&yard, &remote, 1);
    let input = event(&yard, "SessionStart");
    // A search path of its own, since the simulator's executable is shared by every test.
    let bin = yard.scratch.plant().join("bin");
    let git = bin.join(format!("git{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(&bin).unwrap();
    fs::copy(software_plant::git_executable(), &git).unwrap();
    let path = [("PATH", bin.to_str().unwrap().to_owned())];
    let _running = worker(&yard, &input, free_port(), &path);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(batches(&remote), 0);
    fs::remove_file(&git).unwrap();
    covered(&yard, &[&remote], 3600);
    assert!(within(Duration::from_secs(8), || batches(&remote) == 1));
}

#[test]
fn the_worker_delivers_events_while_its_flush_waits_on_a_silent_yard_server() {
    let yard = Yard::new();
    yard.write("codex-session", STAGE_BATCH, &["--host", "codex"]);
    let silent = YardServer::silent();
    let variables = connected(&silent.url());
    write(&yard, &crate::yard::connected::mode::notes(1), &variables);
    let served = Served::start(&yard, &[]);
    let input = event(&yard, "UserPromptSubmit");
    hook(&yard, &input);
    let _running = worker(&yard, &input, served.port, &variables);
    assert!(within(Duration::from_secs(5), || !silent
        .requests()
        .is_empty()));
    assert!(within(Duration::from_secs(5), || {
        let state = crate::yard::codex::state(&yard);
        state["events"].as_array().unwrap().is_empty()
            && state["in_flight"].as_array().unwrap().is_empty()
    }));
    assert_eq!(entries(&yard).len(), 1);
}

#[test]
fn the_first_beat_after_the_time_of_a_version_put_off_flushes_it_and_none_before_does() {
    let yard = Yard::new();
    write(&yard, STAGE_BATCH, &connected("http://127.0.0.1:1"));
    let server = YardServer::putting_off(&[(&keys(&yard)[0], "unknown_report_version")]);
    readdress(&yard, &server.url());
    let variables = connected(&server.url());
    assert_eq!(flush(&yard, &variables).1["later"], 1);
    let input = event(&yard, "SessionStart");
    let _running = worker(&yard, &input, free_port(), &variables);
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(server.requests().len(), 1, "its time has not come");
    later_after(&yard, &server.url(), real_now() - 1);
    assert!(within(Duration::from_secs(8), || server.requests().len() == 2));
}

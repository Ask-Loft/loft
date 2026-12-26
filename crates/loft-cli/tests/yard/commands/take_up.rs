//! Taking up a submission: the main agent of another session waits on an open submission once
//! the session that sent it has not been heard for 60 seconds, no session continues it and no
//! wait holds it; the take-up is an Act, and the submission then counts as sent by the session
//! that took it up. A session is heard through the page server, on its mod's beat or an event it
//! posts, as `~/.yard/sessions.json` records it, and, for a host whose adapter keeps no beat, by a
//! `loft yard wait --heartbeat` that ends pending; no other command that names it records it.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use software_plant::Clock;

use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::{BRANCH, Yard, document, holder, send, until_leased, wait};

/// Records `session` as heard at `at`, as the page server records the beat of its mod.
fn heard(yard: &Yard, session: &str, at: &str) {
    let home = yard.scratch.home().join(".yard");
    std::fs::create_dir_all(&home).unwrap();
    let sessions = json!({ session: at }).to_string();
    std::fs::write(home.join("sessions.json"), sessions).unwrap();
}

/// A Yard Log whose submission session `s1` sent at [`EPOCH`], when its mod was last heard, and
/// the submission's key, with the clock `seconds` later for the commands after.
fn sent_then(seconds: u64) -> (Yard, String) {
    let mut yard = Yard::new();
    let submission = send(&yard, "s1");
    heard(&yard, "s1", "2026-01-01T00:00:00Z");
    yard.clock = Clock::fixed(EPOCH + seconds);
    (yard, submission)
}

#[test]
fn no_command_but_serve_and_a_wait_with_a_heartbeat_records_a_session_as_heard() {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    yard.read("s1", &["--mark-read"]);
    wait(&yard, "s1", &submission, &["--timeout", "0"]);
    yard.run(&["close", "--session", "s1"]);
    let sessions = yard.scratch.home().join(".yard").join("sessions.json");
    assert!(
        !sessions.exists(),
        "a command recorded its session as heard"
    );
}

#[test]
fn another_session_s_main_agent_takes_up_a_submission_whose_session_was_not_heard_for_60_seconds() {
    let (yard, submission) = sent_then(61);
    let (code, waited) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(0));
    assert_eq!(waited["outcome"], "pending");
    assert_eq!(waited["takenUp"], true);
    assert_eq!(waited["revision"], 2);
}

#[test]
fn a_take_up_is_recorded_as_an_act_of_the_session_that_took_it_up() {
    let (yard, submission) = sent_then(61);
    wait(&yard, "s2", &submission, &["--timeout", "0"]);
    let root = std::fs::read_to_string(yard.folder(BRANCH).join("yardlog.yaml")).unwrap();
    assert!(root.contains("what: taken-up"), "{root}");
    assert!(root.contains("session: \"s2\""), "{root}");
    assert!(root.contains("at: 2026-01-01T00:01:01Z"), "{root}");
}

#[test]
fn a_submission_taken_up_counts_from_then_on_as_sent_by_the_session_that_took_it_up() {
    let (yard, submission) = sent_then(61);
    wait(&yard, "s2", &submission, &["--timeout", "0"]);
    let read = yard.read("s2", &[]);
    assert_eq!(read["submissions"][0]["agent"]["session"], "s2");
    let (code, again) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(0));
    assert_eq!(again["takenUp"], false);
}

#[test]
fn a_submission_whose_session_was_heard_within_60_seconds_is_not_taken_up() {
    let (yard, submission) = sent_then(59);
    let (code, refused) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "heard");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("session s1"), "{message}");
    let root = std::fs::read_to_string(yard.folder(BRANCH).join("yardlog.yaml")).unwrap();
    assert!(!root.contains("taken-up"), "{root}");
}

#[test]
fn a_submission_of_a_session_another_continues_is_not_taken_up() {
    let mut yard = Yard::new();
    let submission = send(&yard, "s1");
    yard.run(&["continue", "--session", "s3", "--from", "s1"]);
    yard.clock = Clock::fixed(EPOCH + 61);
    let (code, refused) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "continued");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("s3"), "{message}");
}

#[test]
fn a_subagent_of_another_session_does_not_take_up_a_submission() {
    let (yard, submission) = sent_then(61);
    let (code, refused) = wait(
        &yard,
        "s2",
        &submission,
        &["--timeout", "0", "--agent", "a1", "--agent-type", "Explore"],
    );
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "not-sender");
}

#[test]
fn two_sessions_on_one_branch_never_both_wait_on_one_submission() {
    let (yard, submission) = sent_then(61);
    let mut taking = yard.spawn(&["wait", "--session", "s2", "--submission", &submission]);
    until_leased(&yard, &submission);
    let (code, refused) = wait(&yard, "s3", &submission, &["--timeout", "0"]);
    taking.kill().unwrap();
    taking.wait().unwrap();
    assert_eq!(code, Some(1));
    assert_eq!(refused["outcome"], "refused");
}

/// When each session was last heard; an empty object where none ever was.
fn sessions(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/sessions.json");
    std::fs::read(path).map_or_else(
        |_| json!({}),
        |bytes| serde_json::from_slice(&bytes).unwrap(),
    )
}

const BEAT: [&str; 3] = ["--heartbeat", "--timeout", "0"];

#[test]
fn a_pending_wait_with_a_heartbeat_keeps_its_submission_for_60_seconds_from_its_end() {
    let (mut yard, submission) = sent_then(59);
    yard.clock = Clock::fixed(EPOCH + 59).passing();
    let args = ["--heartbeat", "--timeout", "90"];
    let (code, pending) = wait(&yard, "s1", &submission, &args);
    assert_eq!((code, &pending["outcome"]), (Some(0), &json!("pending")));
    // The time the wait ended at, not the one it began at.
    assert_eq!(sessions(&yard), json!({"s1": "2026-01-01T00:02:29Z"}));
    yard.clock = Clock::fixed(EPOCH + 149 + 59);
    let (code, refused) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "heard", "{refused}");
    yard.clock = Clock::fixed(EPOCH + 149 + 60);
    let (_, taken) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(taken["takenUp"], true, "{taken}");
}

#[test]
fn a_caller_waits_again_at_once_after_a_pending_wait_with_a_heartbeat() {
    let (yard, submission) = sent_then(600);
    for _ in 0..3 {
        let (code, pending) = wait(&yard, "s1", &submission, &BEAT);
        assert_eq!(code, Some(0), "{pending}");
        assert_eq!(pending["outcome"], "pending");
        assert_eq!(pending["takenUp"], false);
    }
}

#[test]
fn only_a_wait_with_a_heartbeat_that_ends_pending_moves_the_time_its_session_was_heard() {
    let (yard, submission) = sent_then(30);
    let before = sessions(&yard);
    wait(&yard, "s1", &submission, &["--timeout", "0"]);
    assert_eq!(sessions(&yard), before, "a wait without `--heartbeat`");
    // Refused: a session that did not send it, a subagent, and one whose lease another holds.
    let refused = [
        vec!["s2"],
        vec!["s1", "--agent", "a1", "--agent-type", "Explore"],
    ];
    for args in refused {
        let (code, _) = wait(&yard, args[0], &submission, &[&args[1..], &BEAT].concat());
        assert_eq!(code, Some(1), "{args:?}");
        assert_eq!(sessions(&yard), before, "{args:?}");
    }
    let mut holding = yard.spawn(&["wait", "--session", "s1", "--submission", &submission]);
    until_leased(&yard, &submission);
    let (code, leased) = wait(&yard, "s1", &submission, &BEAT);
    holding.kill().unwrap();
    holding.wait().unwrap();
    assert_eq!((code, &leased["outcome"]), (Some(1), &json!("refused")));
    assert_eq!(sessions(&yard), before, "a lease another wait holds");
    yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
    let (_, answered) = wait(&yard, "s1", &submission, &BEAT);
    assert_eq!(answered["outcome"], "answered");
    assert_eq!(sessions(&yard), before, "a submission no longer open");
}

#[test]
fn a_heartbeat_that_cannot_be_saved_leaves_the_wait_pending_and_its_session_unheard() {
    let (yard, submission) = sent_then(30);
    let times = yard.scratch.home().join(".yard/sessions.json");
    // Neither read nor written while a directory lies in its place.
    std::fs::remove_file(&times).unwrap();
    std::fs::create_dir(&times).unwrap();
    for _ in 0..2 {
        // The lease is let go of each time.
        let (code, pending) = wait(&yard, "s1", &submission, &BEAT);
        assert_eq!(code, Some(0), "{pending}");
        assert_eq!(pending["outcome"], "pending");
        assert_eq!(pending["blocks"][0]["id"], "q1", "{pending}");
    }
    // Nothing kept of it says that the session was heard.
    std::fs::remove_dir(&times).unwrap();
    assert_eq!(sessions(&yard), json!({}));
    wait(&yard, "s1", &submission, &BEAT);
    assert_eq!(sessions(&yard), json!({"s1": "2026-01-01T00:00:30Z"}));
}

#[test]
fn a_heartbeat_is_its_own_host_s_session_s_alone() {
    let yard = Yard::new();
    let submission = send(&yard, "same");
    let own = wait(&yard, "same", &submission, &BEAT);
    assert_eq!(own.1["outcome"], "pending");
    let heard = json!({"same": "2026-01-01T00:00:00Z"});
    assert_eq!(sessions(&yard), heard);
    // The same id under another host sent nothing here, and is another session.
    let other = [&["--host", "grok-build-tui"], &BEAT[..]].concat();
    let (code, refused) = wait(&yard, "same", &submission, &other);
    assert_eq!(code, Some(1));
    assert_eq!(refused["errors"][0]["kind"], "heard", "{refused}");
    assert_eq!(sessions(&yard), heard);
    let ask = crate::common::yard::ASK
        .replace("shape", "own")
        .replace("q1", "q2");
    let sent = yard.write("same", &ask, &["--host", "grok-build-tui", "--send"]);
    let own = sent["submission"].as_str().unwrap();
    wait(&yard, "same", own, &other);
    let heard =
        json!({"grok-build-tui~same": "2026-01-01T00:00:00Z", "same": "2026-01-01T00:00:00Z"});
    assert_eq!(sessions(&yard), heard);
}

#[test]
fn a_session_that_tries_all_through_a_pending_wait_never_takes_its_submission_up() {
    let (yard, submission) = sent_then(600);
    let waiting = ["wait", "--session", "s1", "--submission", &submission];
    let waiting = [&waiting[..], &["--heartbeat", "--timeout", "2"]].concat();
    let mut waiting = yard.spawn(&waiting);
    until_leased(&yard, &submission);
    let mut seen = Vec::new();
    // Up to the wait's end and once past it, which is where the lease gives way to the heartbeat.
    loop {
        let ended = waiting.try_wait().unwrap().is_some();
        let (code, refused) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
        assert_eq!(code, Some(1), "{refused}");
        seen.push(refused["errors"][0]["kind"].as_str().unwrap().to_owned());
        if ended {
            break;
        }
    }
    assert_eq!(seen.first().map(String::as_str), Some("leased"), "{seen:?}");
    assert_eq!(seen.last().map(String::as_str), Some("heard"), "{seen:?}");
}

#[test]
fn a_session_that_found_the_sender_stopped_asks_again_once_it_holds_the_lease() {
    let (mut yard, submission) = sent_then(600);
    let time = yard.share_time(EPOCH + 600);
    let lease = holder(&yard, &submission).with_extension("lease");
    std::fs::create_dir_all(lease.parent().unwrap()).unwrap();
    // The end of the sender's wait: the lease is held, by no name any more.
    let ending = loft_ports::lock::lock(&lease).unwrap();
    let taking = ["wait", "--session", "s2", "--submission", &submission];
    let taking = yard.spawn(&[&taking[..], &["--timeout", "0"]].concat());
    time.until_waits_for(taking.id(), &lease);
    heard(&yard, "s1", "2026-01-01T00:10:00Z");
    drop(ending);
    time.advance_to_next_end();
    let output = taking.wait_with_output().unwrap();
    let refused = document("wait", &output);
    assert_eq!(output.status.code(), Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "heard", "{refused}");
}

/// A Yard Log whose submission session `s1` sent, the submission's key, and what the files of
/// Yard Log hold once session `s2` has taken it up and let go of it.
fn taken_up_since() -> (Yard, String, BTreeMap<String, Vec<u8>>) {
    let (yard, submission) = sent_then(600);
    let folder = yard.folder(BRANCH);
    let before = snapshot(&folder);
    let (_, taken) = wait(&yard, "s2", &submission, &["--timeout", "0"]);
    assert_eq!(taken["takenUp"], true, "{taken}");
    let after = snapshot(&folder);
    restore(&folder, &before);
    (yard, submission, after)
}

fn restore(folder: &std::path::Path, files: &BTreeMap<String, Vec<u8>>) {
    for (name, bytes) in files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
}

/// What the sender's wait with a heartbeat comes to where session `s2` took the submission up,
/// and was last heard `at`, after the sender found it its own and before it had the lease.
fn overtaken(at: &str) -> (Yard, Option<i32>, Value) {
    let (yard, submission, after) = taken_up_since();
    let lease = holder(&yard, &submission).with_extension("lease");
    let taking = loft_ports::lock::lock(&lease).unwrap();
    let waiting = ["wait", "--session", "s1", "--submission", &submission];
    let waiting = yard.spawn(&[&waiting[..], &BEAT].concat());
    std::thread::sleep(std::time::Duration::from_millis(700));
    restore(&yard.folder(BRANCH), &after);
    heard(&yard, "s2", at);
    drop(taking);
    let output = waiting.wait_with_output().unwrap();
    let waited = document("wait", &output);
    (yard, output.status.code(), waited)
}

#[test]
fn a_sender_overtaken_before_it_holds_the_lease_waits_no_more_and_is_not_heard() {
    let (yard, code, refused) = overtaken("2026-01-01T00:10:00Z");
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["errors"][0]["kind"], "heard", "{refused}");
    assert_eq!(sessions(&yard), json!({"s2": "2026-01-01T00:10:00Z"}));
}

#[test]
fn a_sender_overtaken_by_a_session_that_has_stopped_since_takes_its_submission_up_again() {
    let (yard, code, waited) = overtaken("2026-01-01T00:01:00Z");
    assert_eq!(code, Some(0), "{waited}");
    assert_eq!(waited["takenUp"], true, "{waited}");
    let read = yard.read("s1", &[]);
    assert_eq!(read["submissions"][0]["agent"]["session"], "s1");
}

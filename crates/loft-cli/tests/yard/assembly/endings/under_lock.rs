//! The time of an Act that may start a cycle, read once Yard Log's lock is taken: the person's
//! answer, a return and a withdrawal that waited for the lock are each dated when they took it, so
//! that nothing written while they waited carries a later time.

use std::fs;
use std::time::Duration;

use loft_ports::lock;
use software_plant::Clock;

use super::building;
use crate::common::EPOCH;
use crate::common::yard::{BRANCH, Yard, block, document, send};

/// Runs `loft yard` with `args` while the test holds the lock on Yard Log of `branch`. Once the
/// command waits for the lock, a minute passes and the test lets the lock go; gives the time it
/// then is. The command is given its tree, so that it does not read Yard Log, and so wait for
/// the lock, to find it before it reads the clock.
fn released(yard: &mut Yard, branch: &str, command: &str, args: &[&str]) -> &'static str {
    let time = yard.share_time(EPOCH);
    let path = yard.scratch.0.join(".git/yard");
    let path = path.join(format!("{}.lock", branch.replace('/', "%2F")));
    assert!(path.exists(), "no write took {}", path.display());
    let tree = yard.scratch.0.to_str().unwrap().to_owned();
    let held = lock::lock(&path).unwrap();
    let child = yard.spawn(&[args, &["--session", "s1", "--tree", &tree]].concat());
    time.until_waits_for(child.id(), &path);
    time.advance(Duration::from_secs(60));
    drop(held);
    let output = child.wait_with_output().unwrap();
    let given = document(command, &output);
    assert!(output.status.success(), "{given}");
    yard.clock = Clock::fixed(EPOCH + 60);
    "2026-01-01T00:01:00Z"
}

#[test]
fn an_answer_that_waited_for_yard_log_s_lock_is_dated_when_it_took_it() {
    let mut yard = Yard::new();
    send(&yard, "s1");
    let input = yard.scratch.home().join("answers.json");
    fs::write(&input, r#"[{"block": "q1", "labels": ["Top"]}]"#).unwrap();
    let args = ["answer", "--input", input.to_str().unwrap()];
    let released = released(&mut yard, BRANCH, "answer", &args);
    let read = yard.read("s1", &[]);
    assert_eq!(&block(&read, "q1")["answer"]["act"]["at"], released);
}

#[test]
fn a_withdrawal_that_waited_for_yard_log_s_lock_is_dated_when_it_took_it() {
    let mut yard = Yard::new();
    let submission = send(&yard, "s1");
    let args = ["withdraw", "--submission", &submission];
    let released = released(&mut yard, BRANCH, "withdraw", &args);
    let read = yard.read("s1", &["--submissions"]);
    assert_eq!(&read["sent"][0]["changes"][1]["act"]["at"], released);
}

#[test]
fn a_return_that_waited_for_yard_log_s_lock_is_dated_when_it_took_it() {
    let mut yard = building();
    let reason = "Sizes are missing.";
    let args = ["assembly", "back", "--to", "specify", "--reason", reason];
    let released = released(&mut yard, "feature", "assembly-back", &args);
    let read = yard.read("s1", &[]);
    let back = &read["yardLog"]["assembly"]["returns"][0];
    assert_eq!(&back["returned"]["act"]["at"], released);
}

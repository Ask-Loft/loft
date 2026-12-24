//! The time of an Act that may start a cycle, read once Yard Log's lock is taken: the person's
//! answer, a return and a withdrawal that waited for the lock are each dated when they took it, so
//! that nothing written while they waited carries a later time.

use std::fs;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loft_ports::lock;
use serde_json::Value;
use software_plant::Clock;
use yardlog::Time;

use super::building;
use crate::common::yard::{BRANCH, Yard, block, document, send};

/// Runs `loft yard` with `args` under the system clock while the test holds the lock on Yard Log
/// of `branch`, letting it go after two seconds, and gives the time it was let go. The command
/// is given its tree, so that it does not read Yard Log, and so wait for the lock, to find it
/// before it reads the clock.
fn released(yard: &mut Yard, branch: &str, command: &str, args: &[&str]) -> Time {
    yard.clock = Clock::system();
    let path = yard.scratch.0.join(".git/yard");
    let path = path.join(format!("{}.lock", branch.replace('/', "%2F")));
    assert!(path.exists(), "no write took {}", path.display());
    let tree = yard.scratch.0.to_str().unwrap().to_owned();
    let held = lock::lock(&path).unwrap();
    let mut child = yard.spawn(&[args, &["--session", "s1", "--tree", &tree]].concat());
    std::thread::sleep(Duration::from_secs(2));
    assert!(child.try_wait().unwrap().is_none(), "it waits for the lock");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    drop(held);
    let output = child.wait_with_output().unwrap();
    let given = document(command, &output);
    assert!(output.status.success(), "{given}");
    Time::from_unix_seconds(now.as_secs()).unwrap()
}

/// Asserts that `act` is dated no earlier than `released`.
fn dated_since(act: &Value, released: Time) {
    let at: Time = act["at"].as_str().unwrap().parse().unwrap();
    assert!(at >= released, "{at} came before {released}");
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
    dated_since(&block(&read, "q1")["answer"]["act"], released);
}

#[test]
fn a_withdrawal_that_waited_for_yard_log_s_lock_is_dated_when_it_took_it() {
    let mut yard = Yard::new();
    let submission = send(&yard, "s1");
    let args = ["withdraw", "--submission", &submission];
    let released = released(&mut yard, BRANCH, "withdraw", &args);
    let read = yard.read("s1", &["--submissions"]);
    dated_since(&read["sent"][0]["changes"][1]["act"], released);
}

#[test]
fn a_return_that_waited_for_yard_log_s_lock_is_dated_when_it_took_it() {
    let mut yard = building();
    let reason = "Sizes are missing.";
    let args = ["assembly", "back", "--to", "specify", "--reason", reason];
    let released = released(&mut yard, "feature", "assembly-back", &args);
    let read = yard.read("s1", &[]);
    let back = &read["yardLog"]["assembly"]["returns"][0];
    dated_since(&back["returned"]["act"], released);
}

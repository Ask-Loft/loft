//! `loft yard backfill` and `loft yard flush` never run at once: the backfill holds the flush's
//! lock, `~/.yard/flush.lock`, from before it takes the first entry back until it has put the last.

use std::fs;
use std::io::{BufRead as _, BufReader};
use std::path::PathBuf;
use std::process::Child;
use std::thread;
use std::time::Duration;

use loft_ports::lock;
use serde_json::{Value, json};
use software_plant::YardServer;

use super::taken_back::{FOREIGN, put_dead};
use super::{ADDRESS, backfill, written};
use crate::common::yard::{BRANCH, Yard, block, document};
use crate::yard::connected::flush::outcomes::dead;
use crate::yard::connected::mode::{connected, flush, keys, outbox, pairs, records_sent};

/// The lock of the flush on the machine `yard` runs on.
fn flush_lock(yard: &Yard) -> PathBuf {
    outbox(yard).with_file_name("flush.lock")
}

/// `loft yard <command> --format json` for `endpoint`, running.
fn running(yard: &Yard, command: &str, endpoint: &str) -> Child {
    yard.spawn_with(&[command], &pairs(&connected(endpoint)))
}

/// The document of `command`, running, once it has ended.
fn ended(command: &str, running: Child) -> Value {
    document(command, &running.wait_with_output().unwrap())
}

/// Waits until `reached` holds, for at most 20 seconds.
fn until(reached: impl Fn() -> bool) {
    for _ in 0..1000 {
        if reached() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("not reached within 20 seconds");
}

#[test]
fn a_backfill_waits_for_the_flush_that_holds_the_lock_says_so_once_and_puts_the_rest_after_it() {
    let yard = written();
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    let held = lock::try_lock(&flush_lock(&yard)).unwrap().unwrap();
    let mut waiting = running(&yard, "backfill", ADDRESS);
    let mut said = BufReader::new(waiting.stderr.take().unwrap()).lines();
    let line = said.next().expect("it says that it waits").unwrap();
    assert!(line.contains("flush"), "{line}");
    assert!(line.contains("waiting"), "{line}");
    // A machine too slow to go on by then hides a backfill that does not wait, and fails no other.
    thread::sleep(Duration::from_millis(300));
    assert!(waiting.try_wait().unwrap().is_none(), "it waits");
    assert_eq!(keys(&yard), Vec::<String>::new());
    assert_eq!(dead(&yard).len(), 1, "nothing is taken back either");
    drop(held);
    let done = ended("backfill", waiting);
    assert_eq!((&done["put"], &done["takenBack"]), (&json!(5), &json!(1)));
    assert!(said.next().is_none(), "it says so once");
}

#[test]
fn a_flush_is_busy_while_a_backfill_runs() {
    let yard = written();
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    // Held up at the Yard Log, once it has taken back what was refused.
    let held = yard.hold_lock(BRANCH);
    let backfill = running(&yard, "backfill", ADDRESS);
    until(|| !keys(&yard).is_empty());
    let (code, flushed) = flush(&yard, &connected(ADDRESS));
    assert_eq!((code, &flushed["outcome"]), (Some(0), &json!("busy")));
    drop(held);
    assert_eq!(ended("backfill", backfill)["put"], 5);
    assert!(!lock::is_held(&flush_lock(&yard)).unwrap());
}

#[test]
fn an_entry_put_under_the_key_of_one_a_flush_was_sending_is_sent_by_a_later_flush() {
    let yard = written();
    let server = YardServer::late(Duration::from_millis(1500));
    let read = yard.read("s1", &[]);
    let key = block(&read, "n1")["version"]["key"].as_str().unwrap();
    // Its version alone waits, as an older `loft` wrote it.
    backfill(&yard, &connected(&server.url()));
    for other in keys(&yard).iter().filter(|other| *other != key) {
        fs::remove_file(outbox(&yard).join(format!("{other}.json"))).unwrap();
    }
    let file = outbox(&yard).join(format!("{key}.json"));
    let entry = fs::read_to_string(&file).unwrap();
    fs::write(&file, entry.replacen(r#""id":"n1""#, r#""id":"old""#, 1)).unwrap();
    let flushing = running(&yard, "flush", &server.url());
    until(|| !server.requests().is_empty());
    let done = ended("backfill", running(&yard, "backfill", &server.url()));
    assert_eq!(done["put"], 5);
    let flushed = ended("flush", flushing);
    assert_eq!(flushed["sent"], 1, "{flushed}");
    flush(&yard, &connected(&server.url()));
    let sent: Vec<Value> = records_sent(&server).concat();
    let of_key = |record: &&Value| record["version"]["key"] == key;
    let ids: Vec<&Value> = sent.iter().filter(of_key).map(|sent| &sent["id"]).collect();
    assert_eq!(ids, ["old", "n1"]);
}

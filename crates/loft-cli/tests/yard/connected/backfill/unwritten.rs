//! An outbox that takes no entry: `loft yard backfill` stops there and says so, what it put before
//! stays, and a later run puts the rest. And a lock of the flush that cannot be taken, which stops
//! it before it puts any.

use std::fs;

use serde_json::json;

use super::{ADDRESS, backfill, version_keys, written_on};
use crate::common::yard::{BRANCH, Yard, block};
use crate::yard::connected::mode::{connected, entries, keys, outbox};

#[test]
fn an_entry_that_cannot_be_written_stops_a_backfill_and_a_later_run_puts_the_rest() {
    let mut yard = Yard::new();
    // `feat/a` is read first, and [`BRANCH`] after it.
    written_on(&mut yard, "feat/a");
    written_on(&mut yard, BRANCH);
    let read = yard.read("s1", &[]);
    let key = block(&read, "n1")["version"]["key"].as_str().unwrap();
    // A directory stands where the entry of `n1` goes.
    let taken = outbox(&yard).join(format!("{key}.json"));
    fs::create_dir_all(&taken).unwrap();
    let variables = connected(ADDRESS);
    let (code, stopped) = backfill(&yard, &variables);
    assert_eq!((code, &stopped["outcome"]), (Some(1), &json!("error")));
    let message = stopped["errors"][0]["message"].as_str().unwrap();
    let dir = outbox(&yard).display().to_string();
    assert!(message.contains(&dir), "{message}");
    assert!(message.contains("directory"), "{message}");
    fs::remove_dir(&taken).unwrap();
    let before = keys(&yard);
    assert!((5..10).contains(&before.len()), "{before:?}");
    let (code, done) = backfill(&yard, &variables);
    assert_eq!((code, &done["put"]), (Some(0), &json!(10)));
    assert!(before.iter().all(|key| keys(&yard).contains(key)));
    let records: Vec<_> = entries(&yard)
        .iter()
        .map(|entry| entry["record"].clone())
        .collect();
    assert_eq!(version_keys(&records).len(), 10);
}

#[test]
fn an_outbox_that_cannot_be_made_stops_a_backfill_which_names_it() {
    let mut yard = Yard::new();
    written_on(&mut yard, BRANCH);
    let dir = outbox(&yard);
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    fs::write(&dir, "").unwrap();
    let (code, stopped) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &stopped["outcome"]), (Some(1), &json!("error")));
    let message = stopped["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains(&dir.display().to_string()), "{message}");
}

#[test]
fn a_lock_of_the_flush_that_cannot_be_taken_stops_a_backfill_which_names_the_lock_alone() {
    let mut yard = Yard::new();
    written_on(&mut yard, BRANCH);
    let lock = outbox(&yard).with_file_name("flush.lock");
    fs::create_dir_all(&lock).unwrap();
    let (code, stopped) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &stopped["outcome"]), (Some(1), &json!("error")));
    let message = stopped["errors"][0]["message"].as_str().unwrap();
    let start = format!(
        "the lock of the flush cannot be taken: {}: ",
        lock.display()
    );
    assert!(message.starts_with(&start), "{message}");
    assert!(message.len() > start.len(), "it gives the reason");
    assert!(!message.contains("outbox"), "{message}");
    assert_eq!(keys(&yard), Vec::<String>::new());
}

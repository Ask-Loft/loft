//! Many versions put into the outbox at once: what lies under a version's key already decides what
//! becomes of it, and one that cannot be written ends the putting.

use std::fs;

use serde_json::json;
use yardlog::record::keys::{Key, VersionKey};
use yardlog_store::outbox::{Filled, LeftOut, Source, Version};

use super::{ENDPOINT, entries, entry, outbox};
use crate::common::Scratch;

const OTHER: &str = "https://other.example";

fn key(n: u32) -> String {
    format!("00000000-0000-7000-8000-{n:012}")
}

/// The path of the entry of the version `n`, from the scratch directory.
fn file(n: u32) -> String {
    format!(".yard/outbox/{}.json", key(n))
}

fn block(n: u32) -> Source {
    Source::Block(format!("b{n}"))
}

/// The version `n` of the block `b<n>`, whose record says `text`.
fn version(n: u32, text: &str) -> Version {
    let record = json!({"record": "version", "id": text, "version": {"key": key(n)}});
    Version {
        key: VersionKey::new(Key::parse(&key(n)).unwrap()),
        of: block(n),
        record: record.to_string(),
    }
}

/// Puts `versions` for [`ENDPOINT`].
fn fill(scratch: &Scratch, versions: &[Version]) -> Filled {
    outbox(scratch, ENDPOINT).put_all(versions).unwrap()
}

/// All of `put` put and nothing left out.
fn whole(put: usize) -> Filled {
    Filled {
        put,
        left_out: Vec::new(),
    }
}

#[test]
fn many_versions_put_at_once_give_the_files_that_putting_each_gives() {
    let (one, many) = (Scratch::new(), Scratch::new());
    let versions = [version(1, "one"), version(2, "two")];
    for version in &versions {
        let each = outbox(&one, ENDPOINT);
        each.put(version.key, &version.record).unwrap();
    }
    assert_eq!(fill(&many, &versions), whole(2));
    assert_eq!(many.snapshot(), one.snapshot());
    assert_eq!(entries(&many).len(), 2);
}

#[test]
fn no_version_to_put_makes_no_outbox() {
    let scratch = Scratch::new();
    assert_eq!(fill(&scratch, &[]), whole(0));
    assert!(!scratch.0.join(".yard").exists());
}

#[test]
fn a_version_put_already_counts_as_put_and_its_entry_is_not_written_again() {
    let scratch = Scratch::new();
    let versions = [version(1, "one")];
    fill(&scratch, &versions);
    let path = scratch.0.join(file(1));
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1);
    let held = fs::File::options().write(true).open(&path).unwrap();
    held.set_modified(long_ago).unwrap();
    assert_eq!(fill(&scratch, &versions), whole(1));
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(modified, long_ago);
}

#[test]
fn an_entry_for_this_address_with_another_record_is_replaced() {
    let scratch = Scratch::new();
    fill(&scratch, &[version(1, "as an older loft wrote it")]);
    assert_eq!(fill(&scratch, &[version(1, "one")]), whole(1));
    let (_, held) = entries(&scratch).remove(0);
    assert_eq!(held["record"]["id"], "one");
}

#[test]
fn an_entry_for_another_address_stays_and_its_version_is_left_out_with_that_address() {
    let scratch = Scratch::new();
    scratch.put(&file(1), &entry(OTHER, 1, 1));
    let filled = fill(&scratch, &[version(1, "one"), version(2, "two")]);
    let left_out = LeftOut {
        of: block(1),
        reason: format!("an entry of it waits for {OTHER}"),
    };
    assert_eq!((filled.put, filled.left_out), (1, vec![left_out]));
    let held = fs::read_to_string(scratch.0.join(file(1))).unwrap();
    assert_eq!(held, entry(OTHER, 1, 1));
}

#[test]
fn an_entry_of_a_newer_format_stays_and_its_version_is_left_out() {
    let scratch = Scratch::new();
    scratch.put(&file(1), &entry(ENDPOINT, 1, 2));
    let filled = fill(&scratch, &[version(1, "one"), version(2, "two")]);
    let left_out = LeftOut {
        of: block(1),
        reason: "its entry is of a newer format".to_owned(),
    };
    assert_eq!((filled.put, filled.left_out), (1, vec![left_out]));
    let held = fs::read_to_string(scratch.0.join(file(1))).unwrap();
    assert_eq!(held, entry(ENDPOINT, 1, 2));
}

#[test]
fn a_file_that_is_no_entry_is_replaced() {
    let scratch = Scratch::new();
    scratch.put(&file(1), "{not json");
    let versions = [version(1, "one")];
    assert_eq!(fill(&scratch, &versions), whole(1));
    let (_, held) = entries(&scratch).remove(0);
    assert_eq!(held["record"]["id"], "one");
}

#[test]
fn an_entry_that_cannot_be_written_ends_the_putting_and_a_later_one_puts_the_rest() {
    let scratch = Scratch::new();
    let versions = [version(1, "one"), version(2, "two"), version(3, "three")];
    // A directory stands where the second entry goes.
    let taken = scratch.0.join(file(2));
    fs::create_dir_all(&taken).unwrap();
    let error = outbox(&scratch, ENDPOINT).put_all(&versions).unwrap_err();
    let error = error.to_string();
    let dir = scratch.0.join(".yard").join("outbox");
    assert!(error.contains(&*dir.to_string_lossy()), "{error}");
    assert!(scratch.0.join(file(1)).is_file());
    assert!(!scratch.0.join(file(3)).exists());
    fs::remove_dir(&taken).unwrap();
    assert_eq!(fill(&scratch, &versions), whole(3));
    assert_eq!(entries(&scratch).len(), 3);
}

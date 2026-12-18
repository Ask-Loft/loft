//! Yard Log's passport in the outbox: a write in connected mode that leaves the passport other
//! than it was in the root as the write read it from the folder puts a version of it, keyed before
//! the versions of the blocks the same write saves.

use std::fs;

use serde_json::{Value, json};
use yardlog::codec::ROOT;
use yardlog::write::respond::close;
use yardlog::{Agent, YardLog, YardLogKey};
use yardlog_store::YardStore;

use crate::common::{Tree, read, write};
use crate::outbox::{ENDPOINT, entries, outbox, records};

/// The store of `branch`'s Yard Log in connected mode, opening it with its first write.
fn connected(tree: &Tree, branch: &str) -> YardStore {
    tree.store(branch)
        .with_outbox(Some(outbox(&tree.scratch, ENDPOINT)))
}

fn stage(id: &str) -> Value {
    json!([{"id": id, "kind": "stage", "title": "S"}])
}

fn passports(tree: &Tree) -> Vec<Value> {
    records(&tree.scratch, "root")
}

fn key(record: &Value) -> String {
    record["version"]["key"].as_str().unwrap().to_owned()
}

fn close_yard_log(store: &YardStore) {
    store
        .update(|current: Option<YardLog>| {
            let mut log = current.expect("an open Yard Log");
            let at = log.root.opened.at;
            close(&mut log, Agent::main("s1"), at).unwrap();
            Ok::<_, yardlog_store::YardStoreError>((log, ()))
        })
        .unwrap();
}

#[test]
fn the_write_that_opens_yard_log_puts_one_entry_for_its_passport() {
    let tree = Tree::new();
    write(&connected(&tree, "feat/x"), &stage("s1"));
    let passports = passports(&tree);
    assert_eq!(passports.len(), 1);
    let log = read(&tree.store("feat/x"));
    assert_eq!(passports[0]["yardLog"], log.root.key.to_string());
    assert_eq!(passports[0]["version"]["contents"]["branch"], "feat/x");
    assert_eq!(passports[0]["version"]["contents"]["closed"], Value::Null);
}

#[test]
fn the_write_that_closes_yard_log_puts_one_entry_for_its_passport() {
    let tree = Tree::new();
    let store = connected(&tree, "feat/x");
    write(&store, &stage("s1"));
    close_yard_log(&store);
    let passports = passports(&tree);
    assert_eq!(passports.len(), 2);
    assert_ne!(passports[1]["version"]["contents"]["closed"], Value::Null);
}

#[test]
fn the_first_write_after_the_folder_moved_to_a_renamed_branch_puts_one_entry_with_the_new_name() {
    let tree = Tree::new();
    write(&connected(&tree, "feat/old"), &stage("s1"));
    fs::rename(
        tree.top().join(".yard/feat/old"),
        tree.top().join(".yard/feat/new"),
    )
    .unwrap();
    let store = connected(&tree, "feat/new");
    write(&store, &stage("s2"));
    write(&store, &stage("s3"));
    let passports = passports(&tree);
    assert_eq!(passports.len(), 2);
    assert_eq!(passports[1]["version"]["contents"]["branch"], "feat/new");
}

#[test]
fn a_write_that_changes_no_field_of_the_passport_puts_no_entry_for_it() {
    let tree = Tree::new();
    let store = connected(&tree, "feat/x");
    write(&store, &stage("s1"));
    write(&store, &stage("s2"));
    write(&store, &stage("s1"));
    assert_eq!(passports(&tree).len(), 1);
}

#[test]
fn a_passport_that_a_merge_brings_into_the_root_s_file_puts_no_entry() {
    let tree = Tree::new();
    // Opened without connected mode, as the copy a merge then changes.
    write(&tree.store("feat/x"), &stage("s1"));
    let mut log = read(&tree.store("feat/x"));
    log.root.merged.push(YardLogKey::mint());
    let root = log
        .files()
        .into_iter()
        .find(|(name, _)| name == ROOT)
        .unwrap()
        .1;
    fs::write(tree.top().join(".yard/feat/x").join(ROOT), root).unwrap();
    write(&connected(&tree, "feat/x"), &stage("s2"));
    assert_eq!(passports(&tree), Vec::<Value>::new());
}

#[test]
fn a_later_write_s_version_of_the_passport_has_a_greater_key() {
    let tree = Tree::new();
    let store = connected(&tree, "feat/x");
    write(&store, &stage("s1"));
    close_yard_log(&store);
    let passports = passports(&tree);
    assert_eq!(passports.len(), 2);
    assert!(key(&passports[0]) < key(&passports[1]));
}

#[test]
fn a_write_s_version_of_the_passport_has_a_smaller_key_than_each_block_version_it_saves() {
    let tree = Tree::new();
    write(&connected(&tree, "feat/x"), &stage("s1"));
    let passport = key(&passports(&tree)[0]);
    let blocks: Vec<String> = records(&tree.scratch, "version").iter().map(key).collect();
    assert_ne!(blocks, Vec::<String>::new());
    assert!(
        blocks.iter().all(|block| passport < *block),
        "{passport} {blocks:?}"
    );
}

#[test]
fn a_write_that_changes_the_passport_while_connected_mode_is_off_puts_no_entry() {
    let tree = Tree::new();
    let store = tree.store("feat/x");
    write(&store, &stage("s1"));
    close_yard_log(&store);
    assert_eq!(entries(&tree.scratch), Vec::new());
}

#[test]
fn putting_the_entry_changes_no_byte_of_yard_log_s_files() {
    let tree = Tree::new();
    write(&connected(&tree, "feat/x"), &stage("s1"));
    let passport = key(&passports(&tree)[0]);
    let folder = tree.top().join(".yard/feat/x");
    for entry in fs::read_dir(&folder).unwrap().flatten() {
        if entry.path().is_file() {
            let text = fs::read_to_string(entry.path()).unwrap();
            assert!(!text.contains(&passport), "{}", entry.path().display());
        }
    }
    let log = read(&tree.store("feat/x"));
    for (name, text) in log.files() {
        assert_eq!(
            fs::read_to_string(folder.join(&name)).unwrap(),
            text,
            "{name}"
        );
    }
}

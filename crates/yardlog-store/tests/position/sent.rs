//! The versions of `git.yaml` in the outbox: each write in connected mode that saves the branch's
//! position puts a version of it, the file as the write saved it with its texts cleaned, keyed
//! before the versions of the blocks the same write saves.

use std::fs;

use serde_json::Value;
use yardlog::codec::connected::batch::git_record;
use yardlog::record::keys::VersionKey;

use super::saved::{HEAD, MERGE_BASE, MOVED, Standing, git_yaml, scenario};
use crate::common::{Tree, read};
use crate::outbox::{connected_store, entries, records};

/// The store of `feat/x`'s Yard Log in connected mode, its head `head`.
fn connected(tree: &Tree, head: &str) -> Standing {
    Standing::new(
        connected_store(tree),
        &scenario(tree, Some(head), Some(MERGE_BASE)),
    )
}

fn key(record: &Value) -> String {
    record["version"]["key"].as_str().unwrap().to_owned()
}

#[test]
fn a_write_that_saves_git_yaml_puts_one_entry_holding_the_file() {
    let tree = Tree::new();
    connected(&tree, HEAD).note("n1");
    let git = records(&tree.scratch, "git");
    assert_eq!(git.len(), 1);
    let file = fs::read(git_yaml(&tree, "feat/x")).unwrap();
    let yard_log = read(&tree.store("feat/x")).root.key;
    let expected = git_record(yard_log, VersionKey::mint(), &file).unwrap();
    let expected: Value = serde_json::from_str(&expected).unwrap();
    assert_eq!(
        git[0]["version"]["contents"],
        expected["version"]["contents"]
    );
    assert_eq!(git[0]["yardLog"], yard_log.to_string());
}

#[test]
fn a_write_that_leaves_git_yaml_as_it_is_puts_no_entry_for_it() {
    let tree = Tree::new();
    let store = connected(&tree, HEAD);
    store.note("n1");
    store.note("n2");
    assert_eq!(records(&tree.scratch, "git").len(), 1);
}

#[test]
fn a_later_write_s_version_of_git_yaml_has_a_greater_key() {
    let tree = Tree::new();
    connected(&tree, HEAD).note("n1");
    connected(&tree, MOVED).note("n2");
    let git = records(&tree.scratch, "git");
    assert_eq!(git.len(), 2);
    assert_eq!(git[1]["version"]["contents"]["head"], MOVED);
    assert!(key(&git[0]) < key(&git[1]));
}

#[test]
fn a_write_s_version_of_git_yaml_has_a_smaller_key_than_each_block_version_it_saves() {
    let tree = Tree::new();
    connected(&tree, HEAD).note("n1");
    let git = key(&records(&tree.scratch, "git")[0]);
    let blocks: Vec<String> = records(&tree.scratch, "version").iter().map(key).collect();
    assert_ne!(blocks, Vec::<String>::new());
    assert!(blocks.iter().all(|block| git < *block), "{git} {blocks:?}");
}

#[test]
fn a_write_while_connected_mode_is_off_saves_git_yaml_and_puts_no_entry() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    assert!(git_yaml(&tree, "feat/x").is_file());
    assert_eq!(entries(&tree.scratch), Vec::new());
}

#[test]
fn a_git_yaml_a_merge_brings_into_the_folder_puts_no_entry() {
    let tree = Tree::new();
    // Written apart, without connected mode, as the other copy a merge brings in.
    Standing::at_head(&tree, HEAD).note("n1");
    connected(&tree, HEAD).note("n2");
    assert_eq!(records(&tree.scratch, "git"), Vec::<Value>::new());
}

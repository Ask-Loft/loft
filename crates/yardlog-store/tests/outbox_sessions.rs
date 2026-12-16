//! The versions of session files in the outbox: each write of Yard Log in connected mode that
//! saves a session's activity file or totals file into Yard Log's folder puts a version of it,
//! the file as the write saved it.

use serde_json::{Value, json};
use yardlog_store::session::SessionFile;
use yardlog_store::{YardStore, YardStoreError};

use crate::common::{Tree, agent, at, read, write};
use crate::outbox::{connected_store, entries};

const TOTALS: &[u8] = b"format: yardtokens/2\nsession: s1\ntokens:\n  input: 1\n";
const ACTIVITY: &[u8] = b"session: s1\nturns:\n  - started: 2026-01-01T00:00:00Z\n";

/// A store of `feat/x`'s Yard Log, in connected mode, opened with a stage.
fn opened(tree: &Tree) -> YardStore {
    let store = connected_store(tree);
    write(
        &store,
        &json!([{ "id": "s", "kind": "stage", "title": "S" }]),
    );
    store
}

/// A write that adds a note `id`, so that the write saves whatever live copy differs.
fn note(store: &YardStore, id: &str) {
    write(
        store,
        &json!([{ "id": id, "kind": "note", "stage": "s", "markdown": "N" }]),
    );
}

/// The records of the outbox's versions of session files, in the order of their keys.
fn session_records(tree: &Tree) -> Vec<Value> {
    entries(&tree.scratch)
        .into_iter()
        .map(|(_, entry)| entry["record"].clone())
        .filter(|record| record["record"] == "session")
        .collect()
}

#[test]
fn a_write_that_saves_a_session_s_activity_and_totals_files_puts_one_entry_for_each() {
    let tree = Tree::new();
    let store = opened(&tree);
    store
        .write_session(SessionFile::Activity, "s1", ACTIVITY)
        .unwrap();
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    note(&store, "n1");
    let records = session_records(&tree);
    let mut kinds: Vec<&str> = records
        .iter()
        .map(|r| r["kind"].as_str().unwrap())
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["activity", "tokens"]);
    let yard_log = read(&store).root.key.to_string();
    for record in &records {
        assert_eq!(record["session"], "s1");
        assert_eq!(record["yardLog"], yard_log);
    }
    let tokens = records.iter().find(|r| r["kind"] == "tokens").unwrap();
    assert_eq!(
        tokens["version"]["contents"],
        json!({ "format": "yardtokens/2", "session": "s1", "tokens": { "input": 1 } })
    );
}

#[test]
fn a_write_that_saves_the_files_of_two_sessions_puts_one_entry_for_each_file() {
    let tree = Tree::new();
    let store = opened(&tree);
    for session in ["s1", "s2"] {
        store
            .write_session(SessionFile::Tokens, session, TOTALS)
            .unwrap();
    }
    note(&store, "n1");
    let sessions: Vec<Value> = session_records(&tree)
        .into_iter()
        .map(|record| record["session"].clone())
        .collect();
    assert_eq!(sessions.len(), 2);
    assert!(sessions.contains(&json!("s1")) && sessions.contains(&json!("s2")));
}

#[test]
fn a_later_write_s_version_of_a_session_file_has_the_greater_key() {
    let tree = Tree::new();
    let store = opened(&tree);
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    note(&store, "n1");
    store
        .write_session(
            SessionFile::Tokens,
            "s1",
            b"format: yardtokens/2\nsession: s1\ntokens:\n  input: 2\n",
        )
        .unwrap();
    note(&store, "n2");
    let records = session_records(&tree);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["version"]["contents"]["tokens"]["input"], 1);
    assert_eq!(records[1]["version"]["contents"]["tokens"]["input"], 2);
    assert!(
        records[0]["version"]["key"].as_str().unwrap()
            < records[1]["version"]["key"].as_str().unwrap()
    );
}

#[test]
fn a_write_that_saves_no_session_file_puts_no_entry_for_one() {
    let tree = Tree::new();
    let store = opened(&tree);
    note(&store, "n1");
    assert_eq!(session_records(&tree), Vec::<Value>::new());
    assert_eq!(entries(&tree.scratch).len(), 2, "the stage and the note");
}

#[test]
fn a_live_copy_that_holds_what_the_folder_holds_puts_no_entry_again() {
    let tree = Tree::new();
    let store = opened(&tree);
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    note(&store, "n1");
    note(&store, "n2");
    assert_eq!(session_records(&tree).len(), 1);
}

#[test]
fn closing_yard_log_puts_an_entry_for_each_activity_and_totals_file_it_saves() {
    let tree = Tree::new();
    let store = opened(&tree);
    store
        .write_session(SessionFile::Activity, "s1", ACTIVITY)
        .unwrap();
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    store
        .update(|log| {
            let mut log = log.unwrap();
            yardlog::write::respond::close(&mut log, agent(), at(9)).unwrap();
            Ok::<_, YardStoreError>((log, ()))
        })
        .unwrap();
    assert_eq!(session_records(&tree).len(), 2);
}

#[test]
fn a_consultation_file_that_a_write_saves_puts_no_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    store
        .write_session(SessionFile::Consultation, "s1", b"session: s1\n")
        .unwrap();
    note(&store, "n1");
    assert!(
        store
            .session_path(SessionFile::Consultation, "s1")
            .is_file()
    );
    assert_eq!(session_records(&tree), Vec::<Value>::new());
}

#[test]
fn a_session_file_of_a_newer_format_that_a_write_leaves_as_it_is_puts_no_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    tree.scratch.put(
        "tree/.yard/feat/x/tokens/s1.yaml",
        "format: yardtokens/99\nsession: s1\n",
    );
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    note(&store, "n1");
    assert_eq!(session_records(&tree), Vec::<Value>::new());
}

#[test]
fn a_write_that_saves_session_files_while_connected_mode_is_off_puts_no_entry() {
    let tree = Tree::new();
    let store = tree.store("feat/x");
    write(
        &store,
        &json!([{ "id": "s", "kind": "stage", "title": "S" }]),
    );
    store
        .write_session(SessionFile::Tokens, "s1", TOTALS)
        .unwrap();
    write(
        &store,
        &json!([{ "id": "n1", "kind": "note", "stage": "s", "markdown": "N" }]),
    );
    assert!(store.session_path(SessionFile::Tokens, "s1").is_file());
    assert!(!tree.scratch.0.join(".yard/outbox").exists());
}

#[test]
fn a_session_file_that_a_merge_brings_into_the_folder_puts_no_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    tree.scratch.put(
        "tree/.yard/feat/x/tokens/s9.yaml",
        "format: yardtokens/2\nsession: s9\n",
    );
    note(&store, "n1");
    assert_eq!(session_records(&tree), Vec::<Value>::new());
}

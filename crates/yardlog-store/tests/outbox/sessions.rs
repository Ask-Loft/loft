//! The versions of session files in the outbox: each write of Yard Log in connected mode that
//! saves a session's activity file or totals file into Yard Log's folder puts a version of it,
//! the file as the write saved it, with its texts cleaned.

use serde_json::{Value, json};
use yardlog::codec::connected::batch::{MOST_BYTES, batch, session_record};
use yardlog::record::keys::{VersionKey, YardLogKey};
use yardlog_store::session::SessionFile;
use yardlog_store::{YardStore, YardStoreError};

use crate::common::{Tree, agent, at, read, write};
use crate::outbox::{connected_store, entries, records};

pub(super) const TOTALS: &[u8] = b"format: yardtokens/2\nsession: s1\ntokens:\n  input: 1\n";
pub(super) const ACTIVITY: &[u8] = b"session: s1\nturns:\n  - started: 2026-01-01T00:00:00Z\n";

/// A store of `feat/x`'s Yard Log, in connected mode, opened with a stage.
pub(super) fn opened(tree: &Tree) -> YardStore {
    let store = connected_store(tree);
    stage(&store);
    store
}

/// A write that opens Yard Log with the stage `s`.
pub(super) fn stage(store: &YardStore) {
    write(
        store,
        &json!([{ "id": "s", "kind": "stage", "title": "S" }]),
    );
}

/// The live copy of session `session`'s file of `kind`, holding `bytes`.
pub(super) fn live(store: &YardStore, kind: SessionFile, session: &str, bytes: &[u8]) {
    store.write_session(kind, session, bytes).unwrap();
}

/// A write that adds a note `id`, so that the write saves whatever live copy differs.
pub(super) fn note(store: &YardStore, id: &str) {
    write(
        store,
        &json!([{ "id": id, "kind": "note", "stage": "s", "markdown": "N" }]),
    );
}

/// The records of the outbox's versions of session files, in the order of their keys.
pub(super) fn session_records(tree: &Tree) -> Vec<Value> {
    records(&tree.scratch, "session")
}

#[test]
fn a_write_that_saves_a_session_s_activity_and_totals_files_puts_one_entry_for_each() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(&store, SessionFile::Activity, "s1", ACTIVITY);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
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
        live(&store, SessionFile::Tokens, session, TOTALS);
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
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    let first = session_records(&tree);
    live(&store, SessionFile::Tokens, "s1", REWRITTEN);
    note(&store, "n2");
    let second = session_records(&tree);
    assert_eq!((first.len(), second.len()), (1, 1));
    assert_eq!(first[0]["version"]["contents"]["tokens"]["input"], 1);
    assert_eq!(second[0]["version"]["contents"]["tokens"]["input"], 2);
    assert!(
        first[0]["version"]["key"].as_str().unwrap()
            < second[0]["version"]["key"].as_str().unwrap()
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
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    note(&store, "n2");
    assert_eq!(session_records(&tree).len(), 1);
}

#[test]
fn closing_yard_log_puts_an_entry_for_each_activity_and_totals_file_it_saves() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(&store, SessionFile::Activity, "s1", ACTIVITY);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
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
    live(&store, SessionFile::Consultation, "s1", b"session: s1\n");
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
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    assert_eq!(session_records(&tree), Vec::<Value>::new());
}

#[test]
fn a_write_that_saves_session_files_while_connected_mode_is_off_puts_no_entry() {
    let tree = Tree::new();
    let store = tree.store("feat/x");
    stage(&store);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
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

/// An activity file of session `s1` whose version takes `bytes` bytes alone in a batch.
pub(super) fn activity_of_batch(bytes: u64) -> Vec<u8> {
    let file = |pad: usize| format!("session: s1\nnote: \"{}\"\n", "x".repeat(pad)).into_bytes();
    let alone = |file: &[u8]| {
        let (yard_log, key) = (YardLogKey::mint(), VersionKey::mint());
        let record = session_record(yard_log, "s1", "activity", key, file).unwrap();
        batch(&[record]).len() as u64
    };
    let base = alone(&file(0));
    let sized = file(usize::try_from(bytes - base).unwrap());
    assert_eq!(alone(&sized), bytes);
    sized
}

#[test]
fn a_session_file_too_large_for_a_batch_of_its_own_puts_no_entry_and_names_it() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(
        &store,
        SessionFile::Activity,
        "s1",
        &activity_of_batch(MOST_BYTES + 1),
    );
    let written = write(
        &store,
        &json!([{ "id": "n1", "kind": "note", "stage": "s", "markdown": "N" }]),
    );
    assert_eq!(session_records(&tree), Vec::<Value>::new());
    let warning = written.unsent.expect("a warning");
    assert!(warning.contains("activity/s1.yaml"), "{warning}");
    assert!(warning.contains(".yard/outbox"), "{warning}");
}

#[test]
fn a_write_that_leaves_a_session_file_out_for_its_size_puts_its_other_versions_and_is_kept() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(
        &store,
        SessionFile::Activity,
        "s1",
        &activity_of_batch(MOST_BYTES + 1),
    );
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    let kinds: Vec<Value> = session_records(&tree)
        .into_iter()
        .map(|record| record["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("tokens")]);
    assert_eq!(
        entries(&tree.scratch).len(),
        3,
        "the stage, the note and the totals file"
    );
    assert!(
        read(&store)
            .find(&yardlog::Handle::parse("n1").unwrap())
            .is_some()
    );
}

#[test]
fn a_version_whose_batch_of_one_is_exactly_one_mib_is_put() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(
        &store,
        SessionFile::Activity,
        "s1",
        &activity_of_batch(MOST_BYTES),
    );
    note(&store, "n1");
    assert_eq!(session_records(&tree).len(), 1);
}

pub(super) const REWRITTEN: &[u8] = b"format: yardtokens/2\nsession: s1\ntokens:\n  input: 2\n";

#[test]
fn a_totals_file_rewritten_with_a_live_copy_puts_one_entry_and_the_next_write_none() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    let warning = store.rewrite_session(SessionFile::Tokens, "s1", REWRITTEN);
    assert_eq!(warning.unwrap(), None);
    let records = session_records(&tree);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["version"]["contents"]["tokens"]["input"], 2);
    note(&store, "n2");
    assert_eq!(session_records(&tree), records);
}

#[test]
fn a_totals_file_rewritten_without_a_live_copy_puts_one_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    tree.scratch.put(
        "tree/.yard/feat/x/tokens/s1.yaml",
        "format: yardtokens/1\nsession: s1\n",
    );
    store
        .rewrite_session(SessionFile::Tokens, "s1", REWRITTEN)
        .unwrap();
    let records = session_records(&tree);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["kind"], "tokens");
    assert_eq!(records[0]["session"], "s1");
}

#[test]
fn a_rewrite_while_connected_mode_is_off_puts_no_entry() {
    let tree = Tree::new();
    let store = tree.store("feat/x");
    stage(&store);
    store
        .rewrite_session(SessionFile::Tokens, "s1", REWRITTEN)
        .unwrap();
    assert!(store.session_path(SessionFile::Tokens, "s1").is_file());
    assert!(!tree.scratch.0.join(".yard/outbox").exists());
}

#[test]
fn a_rewrite_whose_yard_log_s_root_does_not_read_is_saved_and_warns_and_puts_no_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    tree.scratch
        .put("tree/.yard/feat/x/yardlog.yaml", "<<<<<<< ours\n");
    let warning = store
        .rewrite_session(SessionFile::Tokens, "s1", REWRITTEN)
        .unwrap()
        .expect("a warning");
    assert_eq!(
        std::fs::read(store.session_path(SessionFile::Tokens, "s1")).unwrap(),
        REWRITTEN
    );
    assert_eq!(session_records(&tree), Vec::<Value>::new());
    assert!(warning.contains("tokens/s1.yaml"), "{warning}");
}

#[test]
fn no_entry_holds_a_session_s_consultation_file_or_an_event() {
    let tree = Tree::new();
    let store = opened(&tree);
    tree.scratch.put(
        ".yard/events/s1.jsonl",
        "{\"name\":\"an-event\",\"session\":\"s1\"}\n",
    );
    live(&store, SessionFile::Activity, "s1", ACTIVITY);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    live(
        &store,
        SessionFile::Consultation,
        "s1",
        b"session: s1\nconsulted: a-consulted-label\n",
    );
    note(&store, "n1");
    let held: Vec<Value> = entries(&tree.scratch)
        .into_iter()
        .map(|(_, entry)| entry["record"].clone())
        .collect();
    assert_eq!(held.len(), 4, "the stage, the note and two session files");
    for record in held {
        assert_ne!(record["kind"], "consultation");
        let text = record.to_string();
        for absent in ["an-event", "a-consulted-label"] {
            assert!(!text.contains(absent), "{absent} in {text}");
        }
    }
}

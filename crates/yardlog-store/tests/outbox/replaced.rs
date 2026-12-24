//! A version of a session's file that waits in the outbox gives way to the next one of the same
//! file: the entry of the version replaced goes once the new one is in place, whichever of a write
//! and `loft yard backfill` put it, and no other entry does.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::codec::connected::batch::{MOST_BYTES, session_record};
use yardlog::record::keys::{VersionKey, YardLogKey};
use yardlog::write::respond::close;
use yardlog_store::session::SessionFile;
use yardlog_store::{Past, YardStore};

use super::sessions::{
    ACTIVITY, REWRITTEN, TOTALS, activity_of_batch, live, note, opened, session_records,
};
use super::{ENDPOINT, entries, outbox};
use crate::common::{Failed, Tree, agent, at, read, write, write_with_git};
use crate::position::saved::{HEAD, MERGE_BASE, MOVED, Standing, scenario};

/// A totals file of `input` tokens, whose last event ended long before the test runs.
fn ended(input: u32) -> String {
    format!(
        "format: yardtokens/3\nsession: s1\nlastEnded: 2026-01-01T00:00:0{input}Z\n\
         tokens:\n  input: {input}\n"
    )
}

/// An activity file whose session ran in the directory `n`.
fn activity(n: u32) -> String {
    format!("session: s1\ncwd: /work/{n}\n")
}

/// The input tokens of each version of a totals file that waits, in the order of their keys.
fn inputs(tree: &Tree) -> Vec<Value> {
    let records = session_records(tree).into_iter();
    records
        .map(|record| record["version"]["contents"]["tokens"]["input"].clone())
        .collect()
}

#[test]
fn three_writes_with_no_batch_gone_leave_one_entry_for_each_session_file_the_last_one_s() {
    let tree = Tree::new();
    let store = opened(&tree);
    for n in 1..=3 {
        live(&store, SessionFile::Activity, "s1", activity(n).as_bytes());
        live(&store, SessionFile::Tokens, "s1", ended(n).as_bytes());
        note(&store, &format!("n{n}"));
    }
    let mut left: Vec<(Value, Value)> = session_records(&tree)
        .into_iter()
        .map(|record| {
            let contents = &record["version"]["contents"];
            let held = match record["kind"].as_str() {
                Some("activity") => &contents["cwd"],
                _ => &contents["tokens"]["input"],
            };
            (record["kind"].clone(), held.clone())
        })
        .collect();
    left.sort_by_key(|(kind, _)| kind.to_string());
    assert_eq!(
        left,
        [
            (json!("activity"), json!("/work/3")),
            (json!("tokens"), json!(3))
        ]
    );
}

#[test]
fn a_totals_file_the_upgrade_rewrites_while_its_earlier_version_waits_has_the_rewrite_s_entry() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    assert_eq!(inputs(&tree), [1]);
    let warning = store.rewrite_session(SessionFile::Tokens, "s1", REWRITTEN);
    assert_eq!(warning.unwrap(), None);
    assert_eq!(inputs(&tree), [2]);
}

#[test]
fn the_entry_the_backfill_put_for_the_version_replaced_goes() {
    let tree = Tree::new();
    let plain = tree.store("feat/x");
    write(
        &plain,
        &json!([{ "id": "s", "kind": "stage", "title": "S" }]),
    );
    live(&plain, SessionFile::Tokens, "s1", ended(1).as_bytes());
    note(&plain, "n1");
    let Past::Held(history) = plain.history().unwrap() else {
        panic!("a Yard Log");
    };
    let outbox = outbox(&tree.scratch, ENDPOINT);
    outbox.put_all(&history.versions).unwrap();
    assert_eq!(inputs(&tree), [1]);
    let store = plain.with_outbox(Some(outbox));
    live(&store, SessionFile::Tokens, "s1", ended(2).as_bytes());
    note(&store, "n2");
    assert_eq!(inputs(&tree), [2]);
}

#[test]
fn the_entry_a_write_put_for_a_version_that_says_when_its_last_event_ended_goes() {
    let tree = Tree::new();
    let store = opened(&tree);
    for n in 1..=2 {
        live(&store, SessionFile::Tokens, "s1", ended(n).as_bytes());
        note(&store, &format!("n{n}"));
        assert_eq!(inputs(&tree), [n]);
    }
}

#[test]
fn an_entry_of_another_session_file_yard_log_or_address_stays() {
    let tree = Tree::new();
    let store = opened(&tree);
    let ours = read(&store).root.key;
    let elsewhere = "https://elsewhere.example";
    // Each differs from the version replaced in one thing alone.
    let others = [
        ("another session", ENDPOINT, ours, "s2", "tokens"),
        ("the other file", ENDPOINT, ours, "s1", "activity"),
        ("another log", ENDPOINT, YardLogKey::mint(), "s1", "tokens"),
        ("another address", elsewhere, ours, "s1", "tokens"),
    ];
    let put = others.map(|(what, endpoint, yard_log, session, kind)| {
        let key = VersionKey::mint();
        let record = session_record(yard_log, session, kind, key, TOTALS).unwrap();
        outbox(&tree.scratch, endpoint).put(key, &record).unwrap();
        (what, format!("{key}.json"))
    });
    live(&store, SessionFile::Tokens, "s1", TOTALS);
    note(&store, "n1");
    live(&store, SessionFile::Tokens, "s1", REWRITTEN);
    note(&store, "n2");
    let left: BTreeSet<String> = entries(&tree.scratch)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for (what, name) in &put {
        assert!(left.contains(name), "the entry of {what}");
    }
    assert_eq!(session_records(&tree).len(), put.len() + 1);
}

/// Writes `n` as the live copies of both files of session `s1`.
fn live_both(store: &YardStore, n: u32) {
    live(store, SessionFile::Activity, "s1", activity(n).as_bytes());
    live(store, SessionFile::Tokens, "s1", ended(n).as_bytes());
}

#[test]
fn each_waiting_version_of_a_block_a_stage_git_yaml_and_the_passport_keeps_its_entry() {
    let tree = Tree::new();
    let store = tree
        .store("feat/x")
        .with_outbox(Some(outbox(&tree.scratch, ENDPOINT)));
    // Opening Yard Log puts the first version of the passport, and its close the second.
    for (n, head) in [(1, HEAD), (2, MOVED)] {
        live_both(&store, n);
        let standing = Standing::new(
            store.clone(),
            &scenario(&tree, Some(head), Some(MERGE_BASE)),
        );
        let batch = json!([
            { "id": "s", "kind": "stage", "title": format!("S{n}") },
            { "id": "n", "kind": "note", "stage": "s", "markdown": format!("N{n}") },
        ]);
        write_with_git(&standing.store, &standing.git, &batch);
    }
    live_both(&store, 3);
    let closed = store.update(|log| {
        let mut log = log.unwrap();
        close(&mut log, agent(), at(60)).unwrap();
        Ok::<_, Failed>((log, ()))
    });
    assert!(closed.is_ok());
    let mut waiting: Vec<String> = entries(&tree.scratch)
        .into_iter()
        .map(|(_, entry)| {
            let record = &entry["record"];
            let of = record["record"].as_str().unwrap();
            let kind = record["kind"].as_str().unwrap_or_default();
            format!("{of} {kind}").trim_end().to_owned()
        })
        .collect();
    waiting.sort();
    assert_eq!(
        waiting,
        [
            "git",
            "git",
            "root",
            "root",
            "session activity",
            "session tokens",
            "version note",
            "version note",
            "version stage",
            "version stage",
        ]
    );
}

#[test]
fn where_the_new_version_is_left_out_the_entry_of_the_one_before_it_stays() {
    let tree = Tree::new();
    let store = opened(&tree);
    live(&store, SessionFile::Activity, "s1", ACTIVITY);
    note(&store, "n1");
    let before = session_records(&tree);
    assert_eq!(before.len(), 1);
    let large = activity_of_batch(MOST_BYTES + 1);
    live(&store, SessionFile::Activity, "s1", &large);
    let batch = json!([{ "id": "n2", "kind": "note", "stage": "s", "markdown": "N" }]);
    assert!(write(&store, &batch).unsent.is_some());
    assert_eq!(session_records(&tree), before);
}

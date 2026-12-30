//! `loft yard backfill` takes back what Yard Server refused: each entry of `dead/` for the address
//! it puts versions for waits in the outbox again, whichever Yard Log it is of, and the result
//! counts them.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use software_plant::YardServer;
use yardlog::codec::connected::entry;

use super::{ADDRESS, backfill, said, written};
use crate::common::yard::{Yard, block};
use crate::yard::connected::flush::outcomes::dead;
use crate::yard::connected::mode::{connected, entries, flush, keys, outbox};
use crate::yard::connected::status::status;

/// The version keys of entries no Yard Log of a test's tree holds.
pub(super) const FOREIGN: [&str; 2] = [
    "00000000-0000-7000-8000-000000000001",
    "00000000-0000-7000-8000-000000000002",
];

/// The file of the entry of the version `key` in `dead/`.
fn dead_file(yard: &Yard, key: &str) -> PathBuf {
    outbox(yard).join("dead").join(format!("{key}.json"))
}

/// Puts into `dead/` an entry for `endpoint` of the version `key`, titled `title`, as refused.
pub(super) fn put_dead(yard: &Yard, endpoint: &str, key: &str, title: &str) {
    let file = dead_file(yard, key);
    let version = json!({ "key": key, "title": title });
    let record = json!({ "record": "version", "id": "old", "version": version });
    let entry = entry::write(endpoint, &record.to_string());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, entry).unwrap();
    fs::write(file.with_extension("json.reason"), "refused too_old\n").unwrap();
}

/// The key of the version of the note `n1`.
fn note_key(yard: &Yard) -> String {
    let read = yard.read("s1", &[]);
    let key = &block(&read, "n1")["version"]["key"];
    key.as_str().unwrap().to_owned()
}

/// Has a Yard Server refuse the version `key` of `yard` as `too_old`, and addresses its entry in
/// `dead/` to `next`, the server the test sends to after it: each simulator has an address of its
/// own.
fn refused_then_for(next: &YardServer, yard: &Yard, key: &str) {
    let server = YardServer::refusing_versions(&[(key, "too_old")]);
    let variables = connected(&server.url());
    backfill(yard, &variables);
    flush(yard, &variables);
    assert_eq!(
        dead(yard),
        [(format!("{key}.json"), "refused too_old".to_owned())]
    );
    let file = dead_file(yard, key);
    let mut entry: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    entry["to"]["endpoint"] = json!(next.url());
    fs::write(&file, entry.to_string()).unwrap();
}

#[test]
fn once_yard_server_holds_a_version_taken_back_status_lists_it_no_more() {
    let yard = written();
    let key = note_key(&yard);
    let server = YardServer::accepting();
    refused_then_for(&server, &yard, &key);
    let variables = connected(&server.url());
    let listed = status(&yard, &variables).1["dead"].clone();
    assert_eq!(listed[0]["file"], format!("{key}.json"));
    let (code, done) = backfill(&yard, &variables);
    assert_eq!((code, &done["takenBack"]), (Some(0), &json!(1)));
    flush(&yard, &variables);
    let records = server.records();
    assert!(records.iter().any(|held| held["version"]["key"] == key));
    assert_eq!(status(&yard, &variables).1["dead"], json!([]));
}

#[test]
fn a_version_taken_back_and_refused_again_is_moved_aside_with_the_new_reason() {
    let yard = written();
    let key = note_key(&yard);
    let server = YardServer::refusing_versions(&[(&key, "invalid_record")]);
    refused_then_for(&server, &yard, &key);
    let variables = connected(&server.url());
    backfill(&yard, &variables);
    assert_eq!(dead(&yard), Vec::new());
    flush(&yard, &variables);
    assert_eq!(
        dead(&yard),
        [(format!("{key}.json"), "refused invalid_record".to_owned())]
    );
}

#[test]
fn an_entry_of_a_yard_log_the_tree_does_not_hold_is_taken_back_too() {
    let yard = written();
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    let (_, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((&done["put"], &done["takenBack"]), (&json!(5), &json!(1)));
    assert!(keys(&yard).contains(&FOREIGN[0].to_owned()));
    assert_eq!(dead(&yard), Vec::new());
}

#[test]
fn a_version_a_yard_log_of_the_tree_holds_goes_as_that_yard_log_gives_it() {
    let yard = written();
    let key = note_key(&yard);
    put_dead(&yard, ADDRESS, &key, "As it was refused");
    let (_, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((&done["put"], &done["takenBack"]), (&json!(5), &json!(1)));
    let entries = entries(&yard);
    let mut of_key = entries
        .iter()
        .filter(|entry| entry["record"]["version"]["key"] == key);
    let record = &of_key.next().unwrap()["record"];
    assert_eq!(
        (&record["id"], &record["kind"]),
        (&json!("n1"), &json!("note"))
    );
    assert_eq!(record["version"]["title"], Value::Null);
    assert!(of_key.next().is_none());
}

#[test]
fn with_no_yard_log_a_backfill_still_takes_back_and_says_so() {
    let yard = Yard::new();
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    let (code, done) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &done["outcome"]), (Some(0), &json!("put")));
    assert_eq!(
        (&done["yardLogs"], &done["put"], &done["takenBack"]),
        (&json!(0), &json!(0), &json!(1))
    );
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    assert_eq!(
        said(&yard),
        [
            "No Yard Log under .yard/: nothing to put",
            "Took back 1 entry that Yard Server refused; `loft yard flush` sends it again",
        ]
    );
}

#[test]
fn a_person_reads_how_many_entries_were_taken_back_and_no_such_line_where_none_was() {
    let yard = written();
    for key in FOREIGN {
        put_dead(&yard, ADDRESS, key, "Elsewhere");
    }
    let lines = said(&yard);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[1],
        "Took back 2 entries that Yard Server refused; `loft yard flush` sends them again"
    );
    assert_eq!(said(&yard), lines[..1]);
}

#[test]
fn a_refused_entry_that_cannot_be_moved_stops_a_backfill_before_it_puts_a_yard_log() {
    let yard = written();
    put_dead(&yard, ADDRESS, FOREIGN[0], "Elsewhere");
    // A directory stands where the entry goes back to.
    let taken = outbox(&yard).join(format!("{}.json", FOREIGN[0]));
    fs::create_dir_all(&taken).unwrap();
    let (code, stopped) = backfill(&yard, &connected(ADDRESS));
    assert_eq!((code, &stopped["outcome"]), (Some(1), &json!("error")));
    let error = &stopped["errors"][0];
    assert_eq!(error["kind"], "outbox");
    let message = error["message"].as_str().unwrap();
    let dir = outbox(&yard).display().to_string();
    assert!(
        message.starts_with(&format!("the outbox {dir} cannot be written: ")),
        "{message}"
    );
    assert_eq!(keys(&yard), [FOREIGN[0]], "the directory alone");
    let stays = (format!("{}.json", FOREIGN[0]), "refused too_old".to_owned());
    assert_eq!(dead(&yard), [stays], "it stays, with its reason");
}

//! The records of a batch of versions a test sends to Yard Server or its simulator: a version of a
//! block, of a session file and of `git.yaml`, each under keys minted for the test, and batches
//! of them.

use serde_json::{Value, json};
use software_plant::yard_server::FORMAT;
use yardlog::Key;

/// A record of a note's version, in Yard Log `yard_log`, holding `markdown`.
pub fn record(yard_log: &str, version: &str, markdown: &str) -> Value {
    json!({
        "record": "version",
        "yardLog": yard_log,
        "stage": Key::mint().to_string(),
        "block": Key::mint().to_string(),
        "kind": "note",
        "id": "contract",
        "version": {
            "key": version,
            "at": "2026-01-01T00:00:00Z",
            "revision": 1,
            "by": { "host": "contract", "session": "s1" },
            "markdown": markdown,
        },
    })
}

/// A record of a version of session `s1`'s file of `kind`, holding `contents`.
pub fn session(kind: &str, contents: &Value) -> Value {
    json!({
        "record": "session", "yardLog": Key::mint().to_string(), "session": "s1", "kind": kind,
        "version": { "key": Key::mint().to_string(), "contents": contents },
    })
}

/// A record of a version of the branch's position, `git.yaml`, holding `contents`.
pub fn git(contents: &Value) -> Value {
    of_yard_log("git", contents)
}

/// A record of a version of Yard Log's passport whose contents are `contents`.
pub fn root(contents: &Value) -> Value {
    of_yard_log("root", contents)
}

/// A record of the kind `record`, of a version whose contents are `contents`, in a fresh Yard Log.
fn of_yard_log(record: &str, contents: &Value) -> Value {
    json!({
        "record": record, "yardLog": Key::mint().to_string(),
        "version": { "key": Key::mint().to_string(), "contents": contents },
    })
}

/// `record` without its version's contents.
pub fn without_contents(mut record: Value) -> Value {
    record["version"]
        .as_object_mut()
        .unwrap()
        .remove("contents");
    record
}

/// A batch of the one record `record`.
pub fn one(record: &Value) -> Value {
    json!({ "format": FORMAT, "records": [record] })
}

/// A batch of `count` fresh versions in one Yard Log.
pub fn fresh(count: usize) -> Value {
    let yard_log = Key::mint().to_string();
    let records: Vec<Value> = (0..count)
        .map(|n| record(&yard_log, &Key::mint().to_string(), &format!("note {n}")))
        .collect();
    json!({ "format": FORMAT, "records": records })
}

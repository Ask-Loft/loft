//! The cleaning of a record's texts reads the text alone, whichever account `loft` runs as.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::codec::ROOT;
use yardlog::codec::connected::batch::record;

use crate::common::yard::{BRANCH, Yard};
use crate::yard::connected::mode::{STAGE_BATCH, connected, entries, write};

/// The record of the version `key` of the branch's Yard Log, as this test's own process builds it
/// from the files.
fn built_here(yard: &Yard, key: &Value) -> Value {
    let read = |name: &str| std::fs::read(yard.folder(BRANCH).join(name)).ok();
    let log = YardLog::read(&read(ROOT).unwrap(), read).unwrap();
    let (stage, block, version) = log
        .versions()
        .find(|(_, _, version)| version.key.to_string() == *key)
        .unwrap();
    serde_json::from_str(&record(log.root.key, stage, block, version)).unwrap()
}

#[test]
fn a_version_put_under_one_account_gives_the_record_that_another_account_builds() {
    let yard = Yard::new();
    write(&yard, STAGE_BATCH, &[]);
    let markdown = "/Users/ada/shelf and /home/grace/shelf";
    let note = json!([{"id": "n1", "kind": "note", "stage": "build", "markdown": markdown}]);
    let mut variables = connected("http://127.0.0.1:1").to_vec();
    for name in ["USER", "LOGNAME", "USERNAME"] {
        variables.push((name, "ada".to_owned()));
    }
    write(&yard, &note.to_string(), &variables);
    let put = entries(&yard).remove(0)["record"].clone();
    assert_eq!(
        put["version"]["markdown"],
        "/Users/user/shelf and /home/user/shelf"
    );
    assert_eq!(put, built_here(&yard, &put["version"]["key"]));
}

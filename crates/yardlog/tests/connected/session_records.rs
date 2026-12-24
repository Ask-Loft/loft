//! The record of a version of a session file: the JSON form of its YAML, with its texts cleaned,
//! beside its Yard Log, its session and its kind.

use serde_json::{Value, json};
use yardlog::codec::connected::batch::session_record;
use yardlog::record::keys::{VersionKey, YardLogKey};

use crate::common::{in_order, members};

/// A totals file as the page server writes it, with a branch and a path in its contents.
const TOTALS: &str = "format: yardtokens/2
session: s1
host: claude-code
firstEnded: 2026-11-05T22:01:46Z
tokens:
  input: 110
  output: 46382
agents:
  - agent: main
    model: claude-opus-5-5
    input: 110
loft:
  - command: \"loft check --tree /home/ada/work/feat/x\"
    branch: feat/x
";

/// An activity file as the page server writes it, with a flag and a stretch of plan mode.
const ACTIVITY: &str = "session: s1
host: claude-code
adapter:
  format: yard-adapter/1
  version: \"2.3.0\"
  capabilities:
    nativeQuestions: true
    taskMirroring: false
turns:
  - started: 2026-11-12T18:49:42Z
    ended: 2026-11-12T18:49:59Z
plans:
  - agent: main
    started: 2026-11-12T18:49:45Z
";

fn record_of(kind: &str, file: &str) -> (Value, YardLogKey, VersionKey) {
    let (text, yard_log, key) = text_of(kind, file);
    (serde_json::from_str(&text).unwrap(), yard_log, key)
}

fn text_of(kind: &str, file: &str) -> (String, YardLogKey, VersionKey) {
    let (yard_log, key) = (YardLogKey::mint(), VersionKey::mint());
    let text = session_record(yard_log, "s1", kind, key, file.as_bytes()).unwrap();
    (text, yard_log, key)
}

#[test]
fn a_session_record_names_its_kind_yard_log_session_and_file_s_kind_and_holds_its_version() {
    let (text, ..) = text_of("tokens", TOTALS);
    let names = [
        "record", "yardLog", "session", "kind", "version", "key", "contents",
    ];
    assert!(in_order(&text, &names), "{text}");
    let (record, yard_log, key) = record_of("tokens", TOTALS);
    assert_eq!(
        members(&record),
        ["kind", "record", "session", "version", "yardLog"]
    );
    assert_eq!(record["record"], "session");
    assert_eq!(record["yardLog"], yard_log.to_string());
    assert_eq!(record["kind"], "tokens");
    assert_eq!(members(&record["version"]), ["contents", "key"]);
    assert_eq!(record["version"]["key"], key.to_string());
}

#[test]
fn the_session_of_a_record_is_the_id_it_is_given() {
    let (yard_log, key) = (YardLogKey::mint(), VersionKey::mint());
    let text = session_record(yard_log, "0c907f14", "activity", key, ACTIVITY.as_bytes()).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(record["session"], "0c907f14");
    assert_eq!(record["kind"], "activity");
}

#[test]
fn the_contents_keep_the_file_s_fields_in_their_order() {
    let (text, ..) = text_of("tokens", TOTALS);
    let contents = &text[text.find("\"contents\":").unwrap()..];
    let names = [
        "format",
        "session",
        "host",
        "firstEnded",
        "tokens",
        "input",
        "output",
        "agents",
        "loft",
    ];
    assert!(in_order(contents, &names), "{contents}");
}

#[test]
fn in_the_contents_a_mapping_is_an_object_and_a_sequence_an_array() {
    let (record, ..) = record_of("activity", ACTIVITY);
    let contents = &record["version"]["contents"];
    assert!(contents["adapter"]["capabilities"].is_object());
    assert_eq!(
        contents["turns"],
        json!([{ "started": "2026-11-12T18:49:42Z", "ended": "2026-11-12T18:49:59Z" }])
    );
}

#[test]
fn in_the_contents_text_keys_times_identifiers_and_enumerated_values_are_strings() {
    let (record, ..) = record_of("activity", ACTIVITY);
    let contents = &record["version"]["contents"];
    assert_eq!(contents["session"], "s1");
    assert_eq!(contents["host"], "claude-code");
    assert_eq!(contents["adapter"]["version"], "2.3.0");
    assert_eq!(contents["turns"][0]["started"], "2026-11-12T18:49:42Z");
    assert_eq!(contents["plans"][0]["agent"], "main");
}

#[test]
fn in_the_contents_an_integer_is_a_number() {
    let (record, ..) = record_of("tokens", TOTALS);
    assert_eq!(
        record["version"]["contents"]["tokens"]["output"],
        json!(46382)
    );
    assert_eq!(
        record["version"]["contents"]["agents"][0]["input"],
        json!(110)
    );
}

#[test]
fn in_the_contents_a_value_written_true_or_false_is_a_boolean() {
    let (record, ..) = record_of("activity", ACTIVITY);
    let capabilities = &record["version"]["contents"]["adapter"]["capabilities"];
    assert_eq!(capabilities["nativeQuestions"], json!(true));
    assert_eq!(capabilities["taskMirroring"], json!(false));
}

#[test]
fn writing_a_session_record_changes_no_byte_of_the_file() {
    let file = TOTALS.as_bytes().to_vec();
    let before = file.clone();
    session_record(
        YardLogKey::mint(),
        "s1",
        "tokens",
        VersionKey::mint(),
        &file,
    )
    .unwrap();
    assert_eq!(file, before);
}

#[test]
fn a_session_record_names_no_path_or_branch_outside_its_contents() {
    let (mut record, ..) = record_of("tokens", TOTALS);
    assert!(record["version"]["contents"].to_string().contains("feat/x"));
    record["version"]["contents"] = Value::Null;
    let rest = record.to_string();
    for absent in ["feat/x", "/home/ada"] {
        assert!(!rest.contains(absent), "the record holds {absent}: {rest}");
    }
}

#[test]
fn a_file_that_does_not_read_gives_no_record() {
    let file = b"session: [s1, s2]\n";
    assert!(session_record(YardLogKey::mint(), "s1", "tokens", VersionKey::mint(), file).is_none());
}

#[test]
fn each_text_of_a_session_file_is_cleaned_plain_or_quoted_and_the_rest_stays() {
    let file = "session: s1
plain: /home/ada/shelf
quoted: \"see C:\\\\Users\\\\ada\\\\x\"
list:
  - /Users/ada
input: 110
";
    let (record, ..) = record_of("activity", file);
    assert_eq!(
        record["version"]["contents"],
        json!({
            "session": "s1",
            "plain": "/home/user/shelf",
            "quoted": "see C:\\Users\\user\\x",
            "list": ["/Users/user"],
            "input": 110,
        })
    );
}

#[test]
fn the_session_s_id_beside_a_version_stays_even_where_it_looks_like_a_path() {
    let (yard_log, key) = (YardLogKey::mint(), VersionKey::mint());
    let id = "/home/ada";
    let text = session_record(yard_log, id, "tokens", key, TOTALS.as_bytes()).unwrap();
    let record: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(record["session"], id);
}

//! Yard Log's passport, seven fields of its root, and the record of a version of it that goes to
//! Yard Server in connected mode.

use serde_json::{Value, json};
use yardlog::codec::connected::batch::{passport, root_record};
use yardlog::codec::write_root;
use yardlog::log::Parent;
use yardlog::record::keys::VersionKey;
use yardlog::{Act, Actor, Key, StageKey, YardLog, YardLogKey};

use crate::common::{at, in_order, main_agent, members};

const FIELDS: [&str; 7] = [
    "branch", "base", "title", "opened", "closed", "parent", "merged",
];

fn opened() -> YardLog {
    YardLog::open("feat/w4", "feat/product", at(0), main_agent())
}

/// The record of a version of `log`'s passport, as JSON text and as the value it reads as.
fn record_of(log: &YardLog) -> (String, Value) {
    let text = root_record(log.root.key, VersionKey::mint(), &passport(&log.root));
    let value = serde_json::from_str(&text).unwrap();
    (text, value)
}

fn closed_by(log: &mut YardLog, actor: Actor) {
    log.root.closed = Some(Act {
        at: at(60),
        revision: 2,
        actor,
    });
}

#[test]
fn a_record_of_the_passport_holds_record_root_its_yard_log_s_key_and_a_version_of_key_and_contents()
{
    let log = opened();
    let (text, record) = record_of(&log);
    assert!(in_order(&text, &["record", "yardLog", "version"]), "{text}");
    assert_eq!(members(&record), ["record", "version", "yardLog"]);
    assert_eq!(record["record"], "root");
    assert_eq!(record["yardLog"], log.root.key.to_string());
    assert_eq!(members(&record["version"]), ["contents", "key"]);
    assert!(in_order(&text, &["key", "contents"]), "{text}");
}

#[test]
fn the_passport_holds_its_seven_fields_in_order() {
    let (text, record) = record_of(&opened());
    let contents = &record["version"]["contents"];
    assert_eq!(contents.as_object().unwrap().len(), FIELDS.len());
    assert!(in_order(&text, &FIELDS), "{text}");
}

#[test]
fn branch_base_and_title_are_strings_as_the_root_holds_them() {
    let log = opened();
    let (_, record) = record_of(&log);
    let contents = &record["version"]["contents"];
    assert_eq!(contents["branch"], json!(log.root.branch));
    assert_eq!(contents["base"], json!(log.root.base));
    assert_eq!(contents["title"], json!(log.root.title));
}

#[test]
fn opened_and_closed_are_the_times_of_their_acts_as_the_root_writes_them() {
    let mut log = opened();
    closed_by(&mut log, Actor::Agent(main_agent()));
    let (_, record) = record_of(&log);
    let contents = &record["version"]["contents"];
    let (opened, closed) = (at(0).to_string(), at(60).to_string());
    assert_eq!(contents["opened"], json!(opened));
    assert_eq!(contents["closed"], json!(closed));
    let root = write_root(&log.root);
    assert!(root.contains(&format!("at: {opened}\n")), "{root}");
    assert!(root.contains(&format!("at: {closed}\n")), "{root}");
}

#[test]
fn closed_is_null_while_the_root_holds_no_close() {
    let (_, record) = record_of(&opened());
    assert_eq!(record["version"]["contents"]["closed"], Value::Null);
}

#[test]
fn parent_is_an_object_of_the_strings_key_and_opened_by_or_null_without_a_parent() {
    let mut log = opened();
    let (_, record) = record_of(&log);
    assert_eq!(record["version"]["contents"]["parent"], Value::Null);
    let parent = Parent {
        key: YardLogKey::mint(),
        opened_by: StageKey::new(Key::mint()),
    };
    log.root.parent = Some(parent);
    let (text, record) = record_of(&log);
    let given = &record["version"]["contents"]["parent"];
    assert_eq!(
        given,
        &json!({"key": parent.key.to_string(), "openedBy": parent.opened_by.to_string()})
    );
    assert!(in_order(&text, &["parent", "key", "openedBy"]), "{text}");
}

#[test]
fn merged_is_an_array_of_the_merged_keys_as_strings_and_empty_where_none_was() {
    let mut log = opened();
    let (_, record) = record_of(&log);
    assert_eq!(record["version"]["contents"]["merged"], json!([]));
    let other = YardLogKey::mint();
    log.root.merged.push(other);
    let (_, record) = record_of(&log);
    assert_eq!(
        record["version"]["contents"]["merged"],
        json!([other.to_string()])
    );
}

#[test]
fn the_record_holds_no_act_no_person_no_path_and_no_branch_outside_contents() {
    let mut log = opened();
    closed_by(
        &mut log,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned(),
        },
    );
    let (text, mut record) = record_of(&log);
    for absent in ["Ada", "ada@example.com", "session-a", "revision", "\"by\""] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
    record["version"]["contents"] = Value::Null;
    let outside = record.to_string();
    for absent in ["feat/w4", "feat/product", "/Users", "/tmp"] {
        assert!(!outside.contains(absent), "{absent} in {outside}");
    }
}

#[test]
fn the_texts_of_the_passport_are_cleaned_in_its_record() {
    let mut log = opened();
    log.root.title = "Move /Users/ada/shelf".to_owned();
    log.root.branch = "/home/ada".to_owned();
    log.root.base = r"C:\Users\ada".to_owned();
    let (_, record) = record_of(&log);
    let contents = &record["version"]["contents"];
    assert_eq!(contents["title"], "Move /Users/user/shelf");
    assert_eq!(contents["branch"], "/home/user");
    assert_eq!(contents["base"], r"C:\Users\user");
}

#[test]
fn passports_that_differ_in_an_account_s_name_alone_are_not_equal() {
    let mut log = opened();
    log.root.title = "/Users/ada".to_owned();
    let before = passport(&log.root);
    log.root.title = "/Users/grace".to_owned();
    assert_ne!(passport(&log.root), before);
}

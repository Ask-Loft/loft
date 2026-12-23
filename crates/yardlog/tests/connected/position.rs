//! The branch's position in git, `git.yaml`: the file a write saves, and the record of a version of
//! it that goes to Yard Server in connected mode.

use serde_json::{Value, json};
use yardlog::codec::connected::batch::git_record;
use yardlog::codec::position::{self, FORMAT, Kept, Position};
use yardlog::record::keys::{VersionKey, YardLogKey};

use crate::common::{at, in_order, members};

const HEAD: &str = "0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b7c8d9e";
const MERGE_BASE: &str = "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d";

fn position(merge_base: Option<&str>) -> Position {
    Position {
        branch: "feat/yard-connected-w4".to_owned(),
        head: HEAD.to_owned(),
        base: "feat/yard-connected".to_owned(),
        merge_base: merge_base.map(str::to_owned),
    }
}

/// The names of the top-level fields of a `git.yaml`, in the order written.
fn field_names(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.starts_with(' '))
        .filter_map(|line| line.split_once(':').map(|(name, _)| name))
        .collect()
}

#[test]
fn a_position_written_reads_back_with_the_time_of_its_write() {
    let written = position(Some(MERGE_BASE));
    let text = position::write(&written, at(0));
    assert_eq!(
        position::read(text.as_bytes()).unwrap(),
        Kept::Position(written, at(0))
    );
}

#[test]
fn the_file_holds_only_the_format_branch_head_base_merge_base_and_time_in_that_order() {
    let text = position::write(&position(Some(MERGE_BASE)), at(0));
    assert_eq!(
        field_names(&text),
        ["format", "branch", "head", "base", "mergeBase", "at"]
    );
    assert!(text.starts_with(&format!("format: {FORMAT}\n")), "{text}");
    assert!(text.contains(&format!("head: {HEAD}\n")), "{text}");
}

#[test]
fn a_merge_base_of_none_is_written_null_and_reads_back_as_none() {
    let text = position::write(&position(None), at(0));
    assert!(text.contains("mergeBase: null\n"), "{text}");
    let Kept::Position(read, _) = position::read(text.as_bytes()).unwrap() else {
        panic!("{text} holds a position");
    };
    assert_eq!(read.merge_base, None);
}

#[test]
fn a_commit_id_of_digits_alone_stays_text_in_the_file_and_in_its_record() {
    let digits = "1".repeat(40);
    let written = Position {
        head: digits.clone(),
        ..position(Some(&digits))
    };
    let text = position::write(&written, at(0));
    assert_eq!(
        position::read(text.as_bytes()).unwrap(),
        Kept::Position(written, at(0))
    );
    let (record, ..) = record_of(&text);
    assert_eq!(record["version"]["contents"]["head"], json!(digits));
    assert_eq!(record["version"]["contents"]["mergeBase"], json!(digits));
}

#[test]
fn every_value_of_the_contents_but_a_null_is_a_string() {
    let written = Position {
        branch: "2024".to_owned(),
        head: "1".repeat(40),
        base: "1.0".to_owned(),
        merge_base: None,
    };
    let (record, ..) = record_of(&position::write(&written, at(0)));
    let contents = record["version"]["contents"].as_object().unwrap();
    for (name, value) in contents {
        if name == "mergeBase" {
            assert_eq!(value, &Value::Null);
        } else {
            assert!(value.is_string(), "{name}: {value}");
        }
    }
}

#[test]
fn a_file_of_another_format_reads_as_that_format() {
    let other = "format: yardgit/2\nbranch: feat/x\nsomething: new\n";
    assert_eq!(
        position::read(other.as_bytes()).unwrap(),
        Kept::Other("yardgit/2".to_owned())
    );
}

#[test]
fn a_file_that_does_not_read_is_an_error_naming_the_file() {
    let error = position::read(b"format: [\n").unwrap_err();
    assert_eq!(error.file, position::FILE);
}

fn record_of(file: &str) -> (Value, YardLogKey, VersionKey) {
    let (text, yard_log, key) = text_of(file);
    (serde_json::from_str(&text).unwrap(), yard_log, key)
}

fn text_of(file: &str) -> (String, YardLogKey, VersionKey) {
    let (yard_log, key) = (YardLogKey::mint(), VersionKey::mint());
    let text = git_record(yard_log, key, file.as_bytes()).unwrap();
    (text, yard_log, key)
}

#[test]
fn a_record_of_git_yaml_holds_its_kind_its_yard_log_and_the_version_s_key_and_contents() {
    let file = position::write(&position(Some(MERGE_BASE)), at(0));
    let (record, yard_log, key) = record_of(&file);
    assert_eq!(members(&record), ["record", "version", "yardLog"]);
    assert_eq!(record["record"], "git");
    assert_eq!(record["yardLog"], yard_log.to_string());
    assert_eq!(members(&record["version"]), ["contents", "key"]);
    assert_eq!(record["version"]["key"], key.to_string());
}

#[test]
fn the_contents_are_the_file_field_for_field_in_the_same_order() {
    let file = position::write(&position(Some(MERGE_BASE)), at(0));
    let (text, ..) = text_of(&file);
    let fields = ["format", "branch", "head", "base", "mergeBase", "at"];
    assert!(in_order(&text, &fields), "{text}");
    let record: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        record["version"]["contents"],
        json!({
            "format": FORMAT,
            "branch": "feat/yard-connected-w4",
            "head": HEAD,
            "base": "feat/yard-connected",
            "mergeBase": MERGE_BASE,
            "at": at(0).to_string(),
        })
    );
}

#[test]
fn a_merge_base_written_null_is_the_json_null_in_the_contents() {
    let file = position::write(&position(None), at(0));
    let (record, _, _) = record_of(&file);
    assert_eq!(record["version"]["contents"]["mergeBase"], Value::Null);
}

#[test]
fn writing_a_git_record_changes_no_byte_of_the_file() {
    let file = position::write(&position(Some(MERGE_BASE)), at(0)).into_bytes();
    let before = file.clone();
    git_record(YardLogKey::mint(), VersionKey::mint(), &file).unwrap();
    assert_eq!(file, before);
}

#[test]
fn a_git_record_names_no_path_or_branch_outside_its_contents() {
    let file = position::write(&position(Some(MERGE_BASE)), at(0));
    let (mut record, ..) = record_of(&file);
    assert!(record["version"]["contents"].to_string().contains("feat/"));
    record["version"]["contents"] = Value::Null;
    let rest = record.to_string();
    assert!(!rest.contains("feat/"), "the record holds a branch: {rest}");
    assert!(
        !rest.contains("/Users/") && !rest.contains("/home/"),
        "{rest}"
    );
}

#[test]
fn a_file_that_does_not_read_gives_no_record() {
    assert_eq!(
        git_record(YardLogKey::mint(), VersionKey::mint(), b"format: [\n"),
        None
    );
}

#[test]
fn each_text_of_git_yaml_is_cleaned() {
    let written = Position {
        branch: "/home/ada/x".to_owned(),
        base: "/Users/ada".to_owned(),
        ..position(None)
    };
    let (record, ..) = record_of(&position::write(&written, at(0)));
    let contents = &record["version"]["contents"];
    assert_eq!(contents["branch"], "/home/user/x");
    assert_eq!(contents["base"], "/Users/user");
    assert_eq!(contents["head"], HEAD);
}

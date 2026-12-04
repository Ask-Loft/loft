//! A totals file of `yardtokens/2` beside the current totals format: it reads as before, the
//! counts it does not hold are absent from its sums, and the next request counted into it writes
//! it in `yardtokens/3`, keeping every count it held.

use std::fs;
use std::path::PathBuf;

use serde_json::json;

use super::{branch, request, served};
use crate::common::served::log_of;
use crate::common::yard::events::{open, post};
use crate::common::yard::{ASK, Yard};

/// A Claude Code session's totals in `yardtokens/2`, on `opus`, under the stage `shape`.
const SECOND: &str = "format: yardtokens/2
session: s1
host: claude-code
firstEnded: 2026-01-01T10:00:01Z
lastEnded: 2026-01-01T10:00:01Z
tokens:
  input: 5
  cacheRead: 4
  cacheWrite: 3
  output: 2
agents:
  - agent: main
    model: opus
    input: 5
    cacheRead: 4
    cacheWrite: 3
    output: 2
";

/// The path of session `s1`'s totals file that Yard Log's readers take: its live copy where
/// there is one, else the copy in Yard Log's folder.
fn path(yard: &Yard) -> PathBuf {
    let branch = branch(yard);
    let live = yard.live(&branch).join("tokens/s1.yaml");
    if live.is_file() {
        live
    } else {
        yard.folder(&branch).join("tokens/s1.yaml")
    }
}

#[test]
fn a_totals_file_of_the_second_format_reads_as_before_and_the_counts_it_does_not_hold_are_absent() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let path = path(&yard);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, SECOND).unwrap();
    let served = served(&yard);
    let sums = &log_of(&yard, &served, &branch(&yard))["tokenSums"];
    let counts = json!({ "input": 5, "cacheRead": 4, "cacheWrite": 3, "output": 2 });
    assert_eq!(sums["all"], counts, "{sums}");
    assert_eq!(sums["agents"][0]["tokens"], counts, "{sums}");
    assert_eq!(sums["agents"][0]["provider"], "unknown", "{sums}");
    assert_eq!(sums["others"], json!({}), "{sums}");
    assert_eq!(sums["agents"][0]["others"], json!({}), "{sums}");
    assert_eq!(sums["cycles"], json!([]), "{sums}");
    assert_eq!(sums["noTask"], json!({}), "{sums}");
    assert_eq!(sums["partial"], false, "{sums}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        SECOND,
        "a read writes nothing"
    );
}

#[test]
fn a_totals_file_of_the_second_format_is_written_in_the_third_by_the_next_request_keeping_its_counts()
 {
    let (yard, served) = open();
    post(&served, &[request(&yard, 1, &json!({}))]);
    drop(served);
    let path = path(&yard);
    let current = fs::read_to_string(&path).unwrap();
    let second = current.replacen("format: yardtokens/3\n", "format: yardtokens/2\n", 1);
    assert_ne!(second, current);
    fs::write(&path, &second).unwrap();
    let served = super::served(&yard);
    post(&served, &[request(&yard, 2, &json!({}))]);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("format: yardtokens/3\n"), "{text}");
    assert!(
        text.contains("tokens:\n  input: 2\n  cacheRead: 2\n  cacheWrite: 2\n  output: 2\n"),
        "{text}"
    );
}

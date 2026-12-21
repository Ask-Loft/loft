//! A batch that gives a field twice, as the relay reads it raw: readers of JSON differ on which of
//! the two counts, so the batch names no caller and no file for certain.

use serde_json::{Value, json};

use super::{posted, relay, specified, turn};
use crate::common::yard::{Yard, document};
use crate::common::{stderr, stdout};

/// What a refusal repeats nothing of.
const SECRET: &str = "SECRET";

fn relay_raw(yard: &Yard, batch: &str) -> std::process::Output {
    yard.run_with(&["claude", "hook", "--observations"], batch)
}

/// `batch` with `field`, as it first stands there, given again before it under the name `again`.
fn repeated(batch: &str, field: &str, again: &str) -> String {
    let (before, after) = batch.split_once(field).unwrap_or_else(|| panic!("{field}"));
    format!("{before}{again},{field}{after}")
}

#[test]
fn a_field_given_twice_at_any_depth_refuses_the_whole_batch_before_any_is_kept_or_posted() {
    let (yard, _served) = specified();
    let turn = turn(&yard);
    let batch = json!({"version": 1, "observations": turn}).to_string();
    for (field, again) in [
        (r#""version":1"#, r#""version":1"#),
        (r#""version":1"#, r#""\u0076ersion":2"#),
        (r#""observations":"#, r#""observations":[]"#),
        (r#""session":"s1""#, r#""session":"SECRET""#),
        (r#""session":"s1""#, r#""\u0073ession":"SECRET""#),
        (r#""kind":"turn.end""#, r#""kind":"turn.end""#),
        (r#""input":{"command""#, r#""input":{"command":"SECRET"}"#),
        (r#""command":"loft"#, r#""\u0063ommand":"SECRET""#),
        (r#""file_path":"#, r#""file_pat\u0068":"SECRET""#),
        (r#""type":"Explore""#, r#""type":"SECRET""#),
        (r#""cacheRead":100"#, r#""cache\u0052ead":1"#),
    ] {
        let output = relay_raw(&yard, &repeated(&batch, field, again));
        assert_eq!(output.status.code(), Some(1), "{again}");
        let refused = document("claude-hook", &output);
        assert_eq!(refused["outcome"], "error", "{again}: {refused}");
        assert_eq!(
            refused["errors"],
            json!([{"kind": "claude-hook", "message": "the batch gives a field twice", "sites": []}]),
            "{again}"
        );
        let said = stdout(&output) + &stderr(&output);
        assert!(!said.contains(SECRET), "{said}");
        assert_eq!(posted(&yard), Vec::<Value>::new(), "{again}");
        let kept = yard.scratch.home().join(".yard/claude/observed");
        assert!(!kept.exists(), "{again}");
    }
    // The same batch with each field once is taken, one name in two objects included.
    let output = relay(&yard, &turn);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(posted(&yard).len(), turn.len());
}

#[test]
fn a_batch_that_is_no_json_is_refused_as_input_that_is_none_whatever_it_gives_twice() {
    let (yard, _served) = specified();
    for batch in [
        "",
        "{",
        r#"{"version":1,"version":1"#,
        r#"{"version":1} {}"#,
    ] {
        let output = relay_raw(&yard, batch);
        assert_eq!(output.status.code(), Some(1), "{batch}");
        let refused = document("claude-hook", &output);
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(message.starts_with("--input: not JSON: "), "{message}");
    }
}

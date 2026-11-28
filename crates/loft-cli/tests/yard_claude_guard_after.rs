//! The guards in the Claude Yard hook after a shell call whose commit they could not read whole
//! before it ran: a script that commits, an amend, a second commit and pathspecs read from a
//! file. A commit made since the call started that holds `spec/` and other files is recorded, at
//! every level, through the shipped binary with simulated git and a running page server.

use serde_json::{Value, json};

use crate::yard::Yard;
use crate::yard_claude_guards::{PRODUCT, guards, running, served};
use crate::yard_claude_hook::hook;

/// Runs `command` as call `call` of session `s1`'s main agent: its `PreToolUse`, then its
/// `PostToolUse` with the head commit `head` changing `files`; gives the `PreToolUse`'s output.
fn ran(yard: &mut Yard, call: &str, command: &str, head: &str, files: &[&str]) -> Value {
    let mut start = running(yard, command);
    start["tool_use_id"] = json!(call);
    let output = hook(yard, &start, None)["hookOutput"].clone();
    yard.git = yard.git.clone().head(head, files);
    let mut end = start;
    end["hook_event_name"] = json!("PostToolUse");
    hook(yard, &end, None);
    output
}

fn recorded() -> Vec<(String, String)> {
    vec![(
        "spec-and-code-in-one-commit".to_owned(),
        "recorded".to_owned(),
    )]
}

#[test]
fn a_commit_a_script_makes_that_holds_spec_and_code_is_recorded_once_made() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().head("c0", &["README.md"]);
    let output = ran(
        &mut yard,
        "t1",
        "sh scripts/save.sh",
        "c1",
        &[PRODUCT, "src/lib.rs"],
    );
    assert_eq!(output, json!({}), "nothing is read before the call");
    assert_eq!(guards(&yard), recorded());
}

#[test]
fn a_call_that_commits_nothing_new_or_only_spec_or_only_code_records_nothing() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().head("c0", &[PRODUCT, "src/lib.rs"]);
    ran(&mut yard, "t1", "ls", "c0", &[PRODUCT, "src/lib.rs"]);
    ran(&mut yard, "t2", "sh scripts/save.sh", "c1", &[PRODUCT]);
    ran(
        &mut yard,
        "t3",
        "sh scripts/save.sh",
        "c2",
        &["src/lib.rs", "loft.trace.yaml"],
    );
    assert_eq!(guards(&yard), Vec::new());
}

#[test]
fn an_amend_and_pathspecs_from_a_file_are_recorded_after_they_run_at_enforce_too() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().head("c0", &[PRODUCT]);
    let amend = ran(
        &mut yard,
        "t1",
        "git commit --amend --no-edit",
        "c1",
        &[PRODUCT, "src/lib.rs"],
    );
    assert_eq!(
        amend,
        json!({}),
        "an amend of nothing staged breaks no rule before it runs"
    );
    ran(
        &mut yard,
        "t2",
        "git commit --pathspec-from-file=paths.txt -m x",
        "c2",
        &[PRODUCT, "src/lib.rs"],
    );
    assert_eq!(guards(&yard), [recorded(), recorded()].concat());
}

#[test]
fn a_second_commit_of_a_call_after_one_the_guard_read_is_recorded() {
    let (mut yard, _served) = served();
    yard.git = yard.git.clone().head("c0", &[PRODUCT]);
    let chained = "git commit -m x && git commit -am y";
    ran(&mut yard, "t1", chained, "c1", &[PRODUCT, "src/lib.rs"]);
    assert_eq!(guards(&yard), recorded());
}

#[test]
fn a_breach_told_before_a_call_is_not_recorded_again_after_it() {
    let (mut yard, _served) = served();
    yard.git = yard
        .git
        .clone()
        .with_config("loft.guards", "warn")
        .with("M ", PRODUCT)
        .with("M ", "src/lib.rs")
        .head("c0", &[PRODUCT]);
    ran(
        &mut yard,
        "t1",
        "git commit -m x",
        "c1",
        &[PRODUCT, "src/lib.rs"],
    );
    assert_eq!(
        guards(&yard),
        [("spec-and-code-in-one-commit".to_owned(), "told".to_owned())]
    );
}

//! `git.yaml` as the commands keep it: a write on a branch with a commit saves where the branch
//! stands, one on a branch with none saves nothing, a publish recorded into a merged branch's Yard
//! Log leaves that Yard Log's file, and git's own failure fails no command.

use std::fs;
use std::path::PathBuf;

use software_plant::git::{Call, HeadCall};
use yardlog::codec::position;

use crate::common::yard::{ASK, BRANCH, Yard, document, merged, on_head as on};

const HEAD: &str = "c0ffee00c0ffee00c0ffee00c0ffee00c0ffee00";
const LATER: &str = "c0ffee11c0ffee11c0ffee11c0ffee11c0ffee11";

const NOTE: &str = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "N"}]"#;

fn git_yaml(yard: &Yard, branch: &str) -> PathBuf {
    yard.folder(branch).join(position::FILE)
}

#[test]
fn a_write_saves_git_yaml_once_the_branch_has_a_commit() {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    assert!(!git_yaml(&yard, BRANCH).exists(), "no commit yet");
    yard.git = on(BRANCH).committed(HEAD, &[]);
    yard.write("s1", NOTE, &[]);
    let text = fs::read_to_string(git_yaml(&yard, BRANCH)).unwrap();
    assert!(text.contains(&format!("head: {HEAD}\n")), "{text}");
    assert!(text.contains(&format!("branch: \"{BRANCH}\"\n")), "{text}");
}

#[test]
fn a_publish_recorded_into_a_merged_branch_s_yard_log_leaves_its_git_yaml() {
    let mut yard = merged();
    let held = "format: yardgit/1\nbranch: \"feat/shelf\"\nhead: x\nbase: \"develop\"\nmergeBase: null\nat: 2026-01-01T00:00:00Z\n";
    fs::write(git_yaml(&yard, BRANCH), held).unwrap();
    yard.git = on("develop").committed(LATER, &[]);
    let output = yard.run(&[
        "published",
        "--branch",
        BRANCH,
        "--session",
        "s2",
        "--note",
        "Published.",
    ]);
    assert_eq!(document("published", &output)["outcome"], "recorded");
    assert_eq!(fs::read_to_string(git_yaml(&yard, BRANCH)).unwrap(), held);
    assert!(!git_yaml(&yard, "develop").exists());
}

#[test]
fn where_git_fails_to_say_where_the_branch_stands_the_write_succeeds_as_it_would() {
    let mut yard = Yard::new();
    yard.git = on(BRANCH).committed(HEAD, &[]).failing(
        Call::Head(HeadCall::Commit),
        128,
        "fatal: something broke\n",
    );
    let output = yard.run_with(&["write", "--session", "s1"], ASK);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(document("write", &output)["outcome"], "written");
    assert!(!git_yaml(&yard, BRANCH).exists());
}

//! What an agent reads of an Assembly paused since its last read: the answers the person gave
//! while it was paused, as new; whether the branch moved since the pause, with both commits; and
//! its tasks as the pause left them.

use serde_json::json;

use crate::common::yard::{Yard, block, document};
use crate::yard::assembly::{ASK_AT_ORDER, STARTED, commit, started};

/// The commit the branch's head moved to while the Assembly was paused.
const MOVED: &str = "d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";

/// The person pauses or resumes the Assembly in the chat, recorded by session `s1`.
fn hold(yard: &Yard, action: &str) {
    let output = yard.run(&["assembly", action, "--session", "s1"]);
    let held = document(&format!("assembly-{action}"), &output);
    assert!(output.status.success(), "{held}");
}

#[test]
fn answers_given_while_the_assembly_was_paused_are_given_to_the_agent_as_new() {
    let yard = started();
    let sent = yard.write("s1", ASK_AT_ORDER, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let read = yard.read("s1", &["--mark-read"]);
    let before = read["revision"].to_string();
    hold(&yard, "pause");
    let answers = json!([{"block": "q1", "labels": ["Top"]}]).to_string();
    let answered = yard.answer("s1", &answers);
    assert_eq!(answered["outcome"], "answered", "{answered}");
    hold(&yard, "resume");
    let since = yard.read("s1", &["--since", &before]);
    assert_eq!(
        block(&since, "q1")["answer"]["labels"],
        json!(["Top"]),
        "{since}"
    );
}

#[test]
fn a_branch_whose_head_moved_since_the_pause_is_reported_as_moved_with_both_commits_once_read() {
    let mut yard = started();
    yard.read("s1", &["--mark-read"]);
    hold(&yard, "pause");
    let unmoved = yard.read("s1", &[]);
    assert!(
        unmoved["yardLog"]["assembly"].get("moved").is_none(),
        "{unmoved}"
    );
    commit(&mut yard, MOVED, 1_700_000_100, "fix", "src/lib.rs");
    let moved = yard.read("s1", &["--mark-read"]);
    assert_eq!(
        moved["yardLog"]["assembly"]["moved"],
        json!({"from": STARTED, "to": MOVED}),
        "{moved}"
    );
    let read_since = yard.read("s1", &[]);
    assert!(
        read_since["yardLog"]["assembly"].get("moved").is_none(),
        "{read_since}"
    );
}

#[test]
fn a_task_left_active_at_the_pause_is_still_active_once_resumed() {
    let yard = started();
    let task = json!([{"id": "t1", "kind": "task", "stage": "order", "title": "Look",
                       "state": "active"}]);
    let written = yard.write("s1", &task.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    hold(&yard, "pause");
    hold(&yard, "resume");
    let read = yard.read("s1", &[]);
    let task = block(&read, "t1");
    assert_eq!(task["version"]["body"]["state"], "active", "{task}");
}

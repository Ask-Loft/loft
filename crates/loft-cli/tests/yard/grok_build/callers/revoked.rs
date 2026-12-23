//! The end of an Agents Window conversation whose main agent had already lost its caller: a definite
//! end still ends the conversation and settles the work its start in the foreground recorded, and
//! makes it one that another conversation can continue, never a caller again.

use std::fs;

use serde_json::{Value, json};

use super::super::activity::all;
use super::super::native::{Client, Tool, merged};
use super::super::workspace::rooted;
use super::super::{
    COMMIT, WINDOW, beside_a_write, context, open, queued, refusing, reply, root, state,
    state_path, told, window, with,
};
use super::evidence::continues;
use super::lifetime::step;
use super::recorded::{command, taken, working};
use crate::common::yard::Yard;
use crate::common::{Scratch, eventually};

const CLIENT: Client = Client::Window;

/// `yard` with a conversation `s3` of its own, which would continue `s2`.
fn beside(yard: Yard) -> Yard {
    context(&yard, &window(&yard, "s3"));
    yard
}

/// Whether `s3` may be recorded to continue `s2`.
fn continued(yard: &Yard) -> bool {
    continues(yard, "s3", "s2")
}

/// What names a background agent in a hook that starts or ends a conversation.
fn background() -> Value {
    json!({"is_background_agent": true})
}

/// Takes the caller of `s2` away, by a start of its conversation as a background agent's.
fn revoke(yard: &Yard) {
    reply(yard, &merged(window(yard, "s2"), &background()));
}

/// Makes the active task of `s2` active again, as its next session would.
fn reopened(yard: &Yard) {
    context(yard, &window(yard, "s2"));
    let output = command(yard, &["task", "step", "--state", "active"], WINDOW, "s2");
    assert!(output.status.success(), "{output:?}");
}

/// A hook of each way the caller of `s2` is taken away without an end of its conversation: a start as
/// a background agent's, as no one's for certain, in several workspaces and in none.
fn revocations(yard: &Yard) -> [Value; 4] {
    [
        merged(window(yard, "s2"), &background()),
        with(window(yard, "s2"), &[("is_background_agent", None)]),
        rooted(yard, json!([root(yard), "/"])),
        rooted(yard, json!([])),
    ]
}

#[test]
fn the_end_of_a_conversation_revoked_before_settles_its_work_once_and_can_be_continued() {
    let yard = beside(working());
    for (at, revoked) in revocations(&yard).into_iter().enumerate() {
        reopened(&yard);
        reply(&yard, &CLIENT.prompt(&yard, "s2", &format!("turn-{at}")));
        let before = queued(&yard, WINDOW, "s2").len();
        reply(&yard, &revoked);
        assert!(!taken(&yard, "s2"), "{revoked}");
        assert_eq!(
            step(&yard),
            "active",
            "a revocation ends no work: {revoked}"
        );
        assert!(!continued(&yard), "{revoked}");
        // The conversation is closed in whatever window it is open in now.
        let end = with(
            CLIENT.session_end(&yard, "s2"),
            &[("workspace_roots", None)],
        );
        for _ in 0..2 {
            assert_eq!(reply(&yard, &end), json!({}), "{revoked}");
            assert_eq!(step(&yard), "open", "{revoked}");
            let events = queued(&yard, WINDOW, "s2");
            assert_eq!(told(&events[before..]), ["turn.end"], "{revoked}");
            assert_eq!(events[before]["dir"], json!(root(&yard)), "{revoked}");
            assert!(!taken(&yard, "s2"), "its end makes it no caller: {revoked}");
        }
        assert!(continued(&yard), "{revoked}");
    }
}

#[test]
fn a_conversation_that_left_for_a_tree_without_loft_ends_where_it_started() {
    let yard = beside(open());
    context(&yard, &window(&yard, "s2"));
    reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
    let plain = Scratch::empty();
    let there = json!({ "workspace_roots": [plain.0.canonicalize().unwrap()] });
    reply(&yard, &merged(window(&yard, "s2"), &there));
    assert!(!taken(&yard, "s2"));
    assert!(!continued(&yard));
    reply(&yard, &merged(CLIENT.session_end(&yard, "s2"), &there));
    let events = queued(&yard, WINDOW, "s2");
    assert_eq!(told(&events), ["turn.start", "turn.end"]);
    assert_eq!(events[1]["dir"], json!(root(&yard)));
    assert!(continued(&yard));
    assert!(!taken(&yard, "s2"));
}

#[test]
fn what_comes_after_the_end_of_a_revoked_conversation_leaves_it_ended() {
    let yard = beside(refusing(working()));
    revoke(&yard);
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    let ended = queued(&yard, WINDOW, "s2");
    let end = merged(CLIENT.session_end(&yard, "s2"), &background());
    for hook in revocations(&yard).into_iter().chain([end]) {
        reply(&yard, &hook);
        assert!(!taken(&yard, "s2"), "{hook}");
        assert!(continued(&yard), "{hook}");
    }
    let commit = CLIENT.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
    all(&yard, &[CLIENT.prompt(&yard, "s2", "turn-two")]);
    assert_eq!(reply(&yard, &commit), CLIENT.allowed());
    assert_eq!(queued(&yard, WINDOW, "s2"), ended);
    // Its next start in the foreground makes it a caller, which no one continues.
    context(&yard, &window(&yard, "s2"));
    assert!(taken(&yard, "s2"));
    assert!(!continued(&yard));
    CLIENT.refusal(&reply(&yard, &commit));
}

#[test]
fn an_end_that_is_not_the_main_agent_s_beyond_doubt_leaves_a_revoked_conversation_as_it_was() {
    let yard = beside(working());
    reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
    revoke(&yard);
    for more in [
        background(),
        json!({"subagent_id": "w1"}),
        json!({"subagent_id": null}),
        json!({"parent_conversation_id": 7}),
    ] {
        reply(&yard, &merged(CLIENT.session_end(&yard, "s2"), &more));
        assert_eq!(step(&yard), "active", "{more}");
        assert_eq!(told(&queued(&yard, WINDOW, "s2")), ["turn.start"], "{more}");
        assert!(!continued(&yard), "{more}");
    }
}

#[test]
fn an_end_with_no_recorded_start_in_the_foreground_makes_no_conversation_one_to_continue() {
    let yard = beside(working());
    let path = state_path(&yard, WINDOW, "s2");
    let whole = state(&yard, WINDOW, "s2");
    // As an earlier `loft` left it, and as another conversation's whose id the file system takes for
    // this one's.
    for foreground in [Value::Null, json!("S2")] {
        let mut kept = whole.clone();
        kept["foreground"] = foreground.clone();
        fs::write(&path, kept.to_string()).unwrap();
        fs::write(path.with_file_name("revoked"), "").unwrap();
        reply(&yard, &CLIENT.session_end(&yard, "s2"));
        assert_eq!(step(&yard), "active", "{foreground}");
        assert!(!taken(&yard, "s2"), "{foreground}");
        assert!(!continued(&yard), "{foreground}");
    }
    // Nor does one of a conversation that never started.
    reply(&yard, &CLIENT.session_end(&yard, "s4"));
    let output = command(&yard, &["continue", "--from", "s4"], WINDOW, "s3");
    assert!(!output.status.success(), "{output:?}");
}

#[test]
fn the_end_of_a_revoked_conversation_told_again_returns_the_task_the_first_could_not() {
    let yard = working();
    revoke(&yard);
    let end = CLIENT.session_end(&yard, "s2");
    let (held, mut first) = beside_a_write(&yard, &end);
    let mark = state_path(&yard, WINDOW, "s2").with_file_name("revoked");
    let ended = || fs::read(&mark).is_ok_and(|mark| mark == b"ended");
    assert!(eventually(ended), "the end is recorded first");
    first.kill().unwrap();
    first.wait().unwrap();
    drop(held);
    assert_eq!(step(&yard), "active");
    reply(&yard, &end);
    assert_eq!(step(&yard), "open");
}

#[cfg(unix)]
#[test]
fn an_end_of_a_revoked_conversation_that_cannot_be_recorded_says_so_and_is_settled_once_it_can_be()
{
    use std::os::unix::fs::PermissionsExt as _;
    let yard = beside(working());
    revoke(&yard);
    let dir = state_path(&yard, WINDOW, "s2");
    let dir = dir.parent().unwrap();
    let set = |bits| fs::set_permissions(dir, fs::Permissions::from_mode(bits)).unwrap();
    let end = CLIENT.session_end(&yard, "s2");
    // One whose files can be read and not changed, and one of which nothing can be told.
    for bits in [0o500, 0o000] {
        set(bits);
        // A person who may write anywhere has no such directory.
        let free = fs::write(dir.join("probe"), "").is_ok();
        let output = super::super::run(&yard, &end);
        set(0o700);
        if free {
            return;
        }
        assert_eq!(output.status.code(), Some(1), "{bits:o}: {output:?}");
        assert_eq!(step(&yard), "active", "{bits:o}");
        assert!(!continued(&yard), "{bits:o}");
    }
    assert_eq!(reply(&yard, &end), json!({}));
    assert_eq!(step(&yard), "open");
    assert!(continued(&yard));
}

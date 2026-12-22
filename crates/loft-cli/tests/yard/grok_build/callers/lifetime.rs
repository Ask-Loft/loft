//! How long a conversation of the Agents Window stays a caller of `loft yard`: from its start in the
//! foreground, over its turns, until it ends or starts again as another agent's.

use std::fs;

use loft_ports::lock;
use serde_json::{Value, json};

use super::super::activity::{all, log};
use super::super::native::{Client, Tool, merged};
use super::super::startup::restarts;
use super::super::{
    COMMIT, WINDOW, beside_a_write, context, kept, open, queued, refusing, reply, root, state_path,
    told, window, with,
};
use super::recorded::{taken, without_a_start, working};
use crate::common::eventually;
use crate::common::served::Served;
use crate::common::yard::{Yard, block};

const CLIENT: Client = Client::Window;

fn step(yard: &Yard) -> Value {
    block(&yard.read("s1", &[]), "step")["version"]["body"]["state"].clone()
}

#[test]
fn a_turn_s_end_leaves_the_caller_and_the_conversation_s_end_does_not_until_it_starts_again() {
    let yard = refusing(working());
    for turn in ["turn-one", "turn-two"] {
        reply(&yard, &CLIENT.prompt(&yard, "s2", turn));
        assert!(taken(&yard, "s2"));
        let ends = match turn {
            "turn-one" => CLIENT.stop(&yard, "s2", turn),
            _ => CLIENT.interrupted(&yard, "s2", turn),
        };
        reply(&yard, &ends);
        assert!(taken(&yard, "s2"), "{turn}");
    }
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    assert!(!taken(&yard, "s2"), "the end");
    // What the client sends of it after its end brings back neither the caller nor any activity.
    let before = kept(&yard);
    all(&yard, &without_a_start(&yard, "s2"));
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    assert!(!taken(&yard, "s2"), "a hook after the end");
    assert_eq!(kept(&yard), before);
    // Its next start does, as the caller it was.
    let briefing = context(&yard, &window(&yard, "s2"));
    assert!(briefing.contains("Your working stage: `own`"), "{briefing}");
    assert!(taken(&yard, "s2"));
    let commit = CLIENT.begins(&yard, "s2", "four", Tool::Runs(COMMIT));
    CLIENT.refusal(&reply(&yard, &commit));
}

#[test]
fn an_end_that_cannot_be_told_from_the_conversation_s_own_ends_its_caller_wherever_it_happens() {
    let yard = working();
    let nested = yard.scratch.0.join("nested");
    fs::create_dir(&nested).unwrap();
    let nested = nested.canonicalize().unwrap();
    for (field, value) in [
        ("workspace_roots", Some(json!([nested]))),
        ("workspace_roots", Some(json!([root(&yard), "/"]))),
        ("workspace_roots", None),
        ("is_background_agent", Some(json!(true))),
        ("is_background_agent", None),
    ] {
        context(&yard, &window(&yard, "s2"));
        let end = with(CLIENT.session_end(&yard, "s2"), &[(field, value.clone())]);
        // The end of a subagent's work is not the conversation's.
        reply(&yard, &merged(end.clone(), &json!({"subagent_id": "w1"})));
        assert!(taken(&yard, "s2"), "a subagent's: {field} {value:?}");
        reply(&yard, &end);
        assert!(!taken(&yard, "s2"), "{field} {value:?}");
    }
}

#[test]
fn a_start_in_the_background_or_of_an_agent_no_one_names_ends_the_caller() {
    let yard = working();
    let held = state_path(&yard, WINDOW, "s2").with_extension("lock");
    for restart in restarts(&yard) {
        // Though another hook holds the state.
        let held = lock::lock(&held).unwrap();
        assert_eq!(reply(&yard, &restart), json!({}));
        assert!(!taken(&yard, "s2"), "{restart}");
        drop(held);
        assert!(!taken(&yard, "s2"), "{restart}");
        context(&yard, &window(&yard, "s2"));
        assert!(taken(&yard, "s2"), "{restart}");
    }
}

#[test]
fn a_conversation_in_the_background_from_its_start_is_no_caller() {
    let yard = open();
    for said in [Some(json!(true)), None] {
        let start = with(window(&yard, "s2"), &[("is_background_agent", said)]);
        assert_eq!(reply(&yard, &start), json!({}));
        assert!(!taken(&yard, "s2"));
    }
}

#[test]
fn an_end_told_again_returns_the_task_that_the_first_was_stopped_before_it_could() {
    let yard = working();
    let (held, mut first) = beside_a_write(&yard, &CLIENT.session_end(&yard, "s2"));
    let mark = state_path(&yard, WINDOW, "s2").with_file_name("revoked");
    assert!(eventually(|| mark.exists()), "the end is recorded first");
    assert!(first.try_wait().unwrap().is_none(), "it waits to release");
    first.kill().unwrap();
    first.wait().unwrap();
    drop(held);
    assert!(!taken(&yard, "s2"), "the first said that it ended");
    assert_eq!(step(&yard), "active");
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    assert_eq!(step(&yard), "open");
}

#[test]
fn a_late_stop_delivers_what_an_ended_conversation_left_and_adds_nothing() {
    let yard = open();
    let whole = ["turn.start", "turn.end"];
    all(
        &yard,
        &[
            CLIENT.start(&yard, "s2"),
            CLIENT.prompt(&yard, "s2", "turn-one"),
            CLIENT.session_end(&yard, "s2"),
        ],
    );
    assert_eq!(told(&queued(&yard, WINDOW, "s2")), whole);
    fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
    let _served = Served::start(&yard, &[]);
    reply(&yard, &CLIENT.stop(&yard, "s2", "turn-two"));
    assert_eq!(told(&log(&yard, CLIENT)), whole);
    assert_eq!(queued(&yard, WINDOW, "s2"), Vec::<Value>::new());
}

#[cfg(unix)]
#[test]
fn an_end_that_cannot_be_recorded_says_so_and_returns_the_task_all_the_same() {
    use std::os::unix::fs::PermissionsExt as _;
    let yard = working();
    let dir = state_path(&yard, WINDOW, "s2");
    let dir = dir.parent().unwrap();
    let set = |bits| fs::set_permissions(dir, fs::Permissions::from_mode(bits)).unwrap();
    set(0o500);
    // A person who may write anywhere has no such directory.
    if fs::write(dir.join("probe"), "").is_ok() {
        set(0o700);
        return;
    }
    let output = super::super::run(&yard, &CLIENT.session_end(&yard, "s2"));
    set(0o700);
    assert_eq!(output.status.code(), Some(1));
    let message = crate::common::yard::document("hook", &output)["errors"][0]["message"].clone();
    assert_eq!(
        message,
        "the hook cannot record that the conversation ended"
    );
    assert_eq!(step(&yard), "open");
}

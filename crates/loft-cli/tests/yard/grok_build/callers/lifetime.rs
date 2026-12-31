//! How long a conversation of the Agents Window stays a caller of `loft yard`: from its start in the
//! foreground, over its turns, until it ends or starts again as another agent's.

use std::fs;
use std::process::Child;
use std::time::Duration;

use loft_ports::lock::{self, Locked};
use serde_json::{Value, json};
use software_plant::{Clock, SharedTime};

use super::super::activity::{all, log};
use super::super::native::{Client, Tool, merged};
use super::super::startup::restarts;
use super::super::{
    COMMIT, WINDOW, begun, beside_a_write, context, kept, open, queued, refused, refusing, reply,
    root, state_path, told, window, with,
};
use super::recorded::{assert_refused, taken, without_a_start, working, works};
use crate::common::served::Served;
use crate::common::yard::{self, ASK, Yard, block, document, holder, send, until_leased};
use crate::common::{EPOCH, Scratch, eventually};

const CLIENT: Client = Client::Window;

pub(super) fn step(yard: &Yard) -> Value {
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
    let start = window(&yard, "s2");
    let torn = [
        json!({"agent_id": "w1", "subagent_id": "w2"}),
        json!({"subagent_id": "w1", "child_conversation_id": "s2"}),
    ];
    let torn = torn.map(|more| merged(start.clone(), &more));
    for restart in restarts(&yard).into_iter().chain(torn) {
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
fn a_subagent_s_start_in_a_conversation_leaves_its_main_agent_the_caller_and_guarded() {
    let yard = refusing(working());
    let start = window(&yard, "s2");
    let named = |more: Value| merged(start.clone(), &more);
    let unsaid = with(start.clone(), &[("is_background_agent", None)]);
    for child in [
        named(json!({"subagent_id": "w1"})),
        named(json!({"agent_id": "w1", "subagent_type": "explorer"})),
        named(json!({"subagent_id": "w1", "parent_conversation_id": "s2",
            "parent_tool_call_id": "call"})),
        merged(unsaid, &json!({"subagent_id": "w1"})),
    ] {
        let before = kept(&yard);
        assert_eq!(reply(&yard, &child), json!({}), "{child}");
        assert_eq!(
            kept(&yard),
            before,
            "{child}: the subagent is no one's activity"
        );
        assert!(taken(&yard, "s2"), "{child}");
    }
    let commit = CLIENT.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
    CLIENT.refusal(&reply(&yard, &commit));
    // In a conversation no start gave a main agent it gives none.
    let other = merged(window(&yard, "s3"), &json!({"subagent_id": "w1"}));
    assert_eq!(reply(&yard, &other), json!({}));
    assert!(!taken(&yard, "s3"));
}

#[test]
fn an_end_settles_the_work_where_the_start_was_recorded_whatever_workspace_it_names() {
    let gone = |yard: &Yard| json!([yard.scratch.0.canonicalize().unwrap().join("gone")]);
    for at in 0..4 {
        let yard = working();
        let nested = yard.scratch.0.join("nested");
        fs::create_dir(&nested).unwrap();
        fs::write(nested.join("loft.lock.json"), "{}").unwrap();
        let roots = [
            None,
            Some(json!([])),
            Some(gone(&yard)),
            Some(json!([nested.canonicalize().unwrap()])),
        ];
        let roots = &roots[at];
        reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
        let end = with(
            CLIENT.session_end(&yard, "s2"),
            &[("workspace_roots", roots.clone())],
        );
        assert_eq!(step(&yard), "active");
        for _ in 0..2 {
            assert_eq!(reply(&yard, &end), json!({}), "{roots:?}");
            assert_eq!(step(&yard), "open", "{roots:?}");
            let events = queued(&yard, WINDOW, "s2");
            assert_eq!(told(&events), ["turn.start", "turn.end"], "{roots:?}");
            assert!(
                events
                    .iter()
                    .all(|event| event["dir"] == json!(root(&yard)))
            );
        }
        assert!(!taken(&yard, "s2"), "{roots:?}");
    }
}

#[test]
fn an_end_no_main_agent_is_known_to_have_sent_ends_the_caller_and_settles_nothing_of_it() {
    for more in [
        json!({"is_background_agent": true}),
        json!({"subagent_id": null}),
        json!({"subagent_id": " "}),
        json!({"parent_conversation_id": 7}),
    ] {
        let yard = working();
        reply(&yard, &CLIENT.prompt(&yard, "s2", "turn-one"));
        reply(&yard, &merged(CLIENT.session_end(&yard, "s2"), &more));
        assert!(!taken(&yard, "s2"), "{more}");
        assert_eq!(step(&yard), "active", "{more}");
        assert_eq!(told(&queued(&yard, WINDOW, "s2")), ["turn.start"], "{more}");
    }
}

#[test]
fn an_end_whose_workspace_was_renamed_since_ends_the_caller_and_settles_the_work_elsewhere() {
    let yard = open();
    let begun = Scratch::empty();
    let start = begun.0.canonicalize().unwrap().join("repository");
    fs::create_dir_all(start.join("spec")).unwrap();
    fs::write(start.join("loft.lock.json"), "{}").unwrap();
    let there = json!({ "workspace_roots": [start] });
    context(&yard, &merged(window(&yard, "s2"), &there));
    // Its working stage lies in another worktree, which stays.
    works(&yard, CLIENT, &["--tree", "."]);
    let end = merged(CLIENT.session_end(&yard, "s2"), &there);
    // A path that is none is still refused, and ends nothing.
    for wrong in [json!(["relative"]), json!([7]), json!("text")] {
        refused(
            &yard,
            &with(end.clone(), &[("workspace_roots", Some(wrong))]),
        );
    }
    fs::rename(&start, start.with_file_name("renamed")).unwrap();
    assert!(taken(&yard, "s2"), "until its end");
    // A hook that ends nothing and names it is refused as before.
    let prompt = merged(CLIENT.prompt(&yard, "s2", "turn-one"), &there);
    refused(&yard, &prompt);
    assert_eq!(reply(&yard, &end), json!({}));
    assert!(!taken(&yard, "s2"));
    assert_eq!(step(&yard), "open");
}

/// A wait of `s2` on `submission`, with `extra` arguments.
fn spawn_wait(yard: &Yard, submission: &str, extra: &[&str]) -> Child {
    let wait = [
        "wait",
        "--host",
        WINDOW,
        "--session",
        "s2",
        "--submission",
        submission,
    ];
    yard.spawn(&[&wait[..], extra].concat())
}

/// A wait of `s2` with a heartbeat and `extra` arguments, once it has the lease, on the submission of
/// a question of its own, with the submission.
fn waits(yard: &Yard, extra: &[&str]) -> (Child, String) {
    let ask = ASK.replace("shape", "asks");
    let sent = yard.write("s2", &ask, &["--host", WINDOW, "--send"]);
    let submission = sent["submission"].as_str().unwrap().to_owned();
    let wait = spawn_wait(yard, &submission, &[&["--heartbeat"], extra].concat());
    until_leased(yard, &submission);
    (wait, submission)
}

/// A wait of `s2` that ended pending after a second and whose beat, which would tell that `s2` was
/// heard, waits for the lock of the Yard home.
struct HeldUp {
    wait: Child,
    time: SharedTime,
    home: Locked,
}

/// Has a wait of `s2` in `yard` come to its beat while the test holds the lock of the Yard home, 30
/// seconds after the conversation's start.
fn held_up(yard: &mut Yard) -> HeldUp {
    let time = yard.share_time(EPOCH + 30);
    let (wait, _) = waits(yard, &["--timeout", "1"]);
    // Moved any sooner, the time would pass before the run begins the wait that it is to end.
    time.until_waits(wait.id());
    let path = yard.scratch.home().join(".yard/lock");
    let home = lock::lock(&path).unwrap();
    time.advance(Duration::from_secs(1));
    time.until_waits_for(wait.id(), &path);
    HeldUp { wait, time, home }
}

#[test]
fn a_wait_whose_conversation_ends_is_refused_at_once_and_leaves_its_submission_to_others() {
    let revoked = |yard: &Yard| {
        let background = json!({"is_background_agent": true});
        [
            CLIENT.session_end(yard, "s2"),
            merged(window(yard, "s2"), &background),
        ]
    };
    for at in 0..2 {
        let mut yard = begun(CLIENT);
        yard.clock = Clock::fixed(EPOCH + 30);
        let (mut wait, submission) = waits(&yard, &[]);
        let heard = yard.home_file("sessions.json");
        // A turn's end is no end of the wait.
        reply(&yard, &CLIENT.stop(&yard, "s2", "turn-one"));
        std::thread::sleep(Duration::from_millis(600));
        assert!(wait.try_wait().unwrap().is_none(), "{at}");
        reply(&yard, &revoked(&yard)[at]);
        let ended = eventually(|| wait.try_wait().unwrap().is_some());
        if !ended {
            wait.kill().unwrap();
        }
        assert!(ended, "{at}: the wait goes on");
        assert_refused(&["wait"], &wait.wait_with_output().unwrap());
        assert_eq!(yard.home_file("sessions.json"), heard, "{at}: a heartbeat");
        yard.clock = Clock::fixed(EPOCH + 60);
        let (code, taken) = yard::wait(&yard, "s1", &submission, &["--timeout", "0"]);
        assert_eq!(code, Some(0), "{at}: {taken}");
        assert_eq!(taken["takenUp"], true, "{at}: {taken}");
    }
}

#[test]
fn a_wait_whose_conversation_ends_before_it_has_the_lease_takes_nothing_up() {
    let yard = begun(CLIENT);
    let submission = send(&yard, "s1");
    let lease = holder(&yard, &submission).with_extension("lease");
    fs::create_dir_all(lease.parent().unwrap()).unwrap();
    // The lease is held by no name, as while another wait ends.
    let ending = lock::lock(&lease).unwrap();
    let wait = spawn_wait(&yard, &submission, &["--timeout", "0"]);
    std::thread::sleep(Duration::from_millis(700));
    reply(&yard, &CLIENT.session_end(&yard, "s2"));
    drop(ending);
    assert_refused(&["wait"], &wait.wait_with_output().unwrap());
    let read = yard.read("s1", &[]);
    assert_eq!(read["submissions"][0]["agent"]["session"], "s1", "{read}");
}

#[test]
fn a_heartbeat_held_up_until_the_conversation_ended_is_not_sent() {
    let mut yard = begun(CLIENT);
    let heard = yard.home_file("sessions.json");
    let HeldUp { wait, time, home } = held_up(&mut yard);
    fs::write(
        state_path(&yard, WINDOW, "s2").with_file_name("revoked"),
        "ended",
    )
    .unwrap();
    drop(home);
    time.advance_to_next_end();
    assert_refused(&["wait"], &time.output_of(wait));
    assert_eq!(yard.home_file("sessions.json"), heard);
}

#[test]
fn a_heartbeat_that_has_the_lock_only_once_its_time_is_up_is_not_sent() {
    let mut yard = begun(CLIENT);
    let heard = yard.home_file("sessions.json");
    let HeldUp { wait, time, home } = held_up(&mut yard);
    drop(home);
    time.advance(Duration::from_secs(5));
    let waited = document("wait", &time.output_of(wait));
    assert_eq!(waited["outcome"], "pending", "{waited}");
    assert_eq!(yard.home_file("sessions.json"), heard);
}

#[test]
fn a_heartbeat_that_cannot_be_saved_leaves_the_wait_of_a_caller_pending_and_refuses_any_other() {
    let [mut caller, mut other] = [begun(CLIENT), begun(CLIENT)];
    let heard = [&caller, &other].map(|yard| yard.home_file("sessions.json"));
    let [pending, refused] = [&mut caller, &mut other].map(held_up);
    let mark = state_path(&other, WINDOW, "s2").with_file_name("revoked");
    fs::write(mark, "ended").unwrap();
    // The lock of each Yard home stays held for as long as the beat tries for it.
    let [pending, refused] = [pending, refused].map(|held| {
        held.time.advance(Duration::from_secs(5));
        let output = held.time.output_of(held.wait);
        drop(held.home);
        output
    });
    let pending = document("wait", &pending);
    assert_eq!(pending["outcome"], "pending", "{pending}");
    assert_refused(&["wait"], &refused);
    let since = [&caller, &other].map(|yard| yard.home_file("sessions.json"));
    assert_eq!(since, heard);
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
    let message = document("hook", &output)["errors"][0]["message"].clone();
    assert_eq!(
        message,
        "the hook cannot record that the conversation ended"
    );
    assert_eq!(step(&yard), "open");
}

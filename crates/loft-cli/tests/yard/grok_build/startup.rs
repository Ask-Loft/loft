//! What a session start gives each client's agent: the Agents Window its briefing, read as its
//! own caller, and the Terminal UI nothing.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::native::{Client, Tool, merged};
use super::{
    TERMINAL, WINDOW, begun, context, open, queued, reply, run, state, state_path, stopped,
};
use super::{terminal, told, window, with};
use crate::common::stderr;
use crate::common::yard::{ASK, BRANCH, Yard, block, document};

#[test]
fn the_agents_window_is_briefed_as_a_marked_read_would_brief_its_caller() {
    let hooked = begun(Client::Window);
    let by_hand = begun(Client::Window);
    // The conversation owns the stage and sent the question, which only its own briefing says.
    for yard in [&hooked, &by_hand] {
        yard.write("s2", ASK, &["--host", WINDOW, "--send"]);
        yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
    }
    let read = by_hand.read("s2", &["--host", WINDOW, "--context", "--mark-read"]);
    let briefing = read["context"]["text"].as_str().unwrap();
    assert!(
        briefing.contains("Your working stage: `shape`"),
        "{briefing}"
    );
    let briefing = briefing.replace(&super::root(&by_hand), &super::root(&hooked));
    let text = context(&hooked, &window(&hooked, "s2"));
    let caller = "Yard caller: --host grok-build --session=s2. \
                  Use these arguments for Yard commands.";
    assert_eq!(text, format!("{briefing}\n{caller}"));
    // Both record the one revision, for the one caller, each of its own Yard Log.
    let marked = |yard: &Yard| {
        let read = yard.home_file("last-read.json");
        let logs: Vec<_> = read.as_object().unwrap().values().cloned().collect();
        logs
    };
    assert_eq!(
        marked(&hooked),
        [json!({"grok-build~s2": read["revision"]})]
    );
    assert_eq!(marked(&hooked), marked(&by_hand));
    // What was read is not told again.
    let again = context(&hooked, &window(&hooked, "s2"));
    assert!(!again.contains("Answered or decided"), "{again}");
    // Another conversation is not told it owns the stage.
    let other = context(&hooked, &window(&hooked, "s3"));
    assert!(other.contains("You have no working stage."), "{other}");
}

/// Session ids that `loft` would read as options of its own, were they arguments by themselves,
/// and one it would not.
pub const DASHED: [&str; 6] = ["-demo", "--demo", "-h", "--", "-", "s2"];

#[test]
fn the_arguments_an_agent_is_given_name_it_though_its_id_begins_with_a_dash() {
    for session in DASHED {
        let yard = open();
        let text = context(&yard, &window(&yard, session));
        let (_, caller) = text.split_once("Yard caller: ").unwrap();
        let (caller, _) = caller.split_once(". Use these").unwrap();
        let caller: Vec<&str> = caller.split(' ').collect();
        let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "x"}]"#;
        let written = yard.run_with(&[&["write"], &caller[..]].concat(), note);
        assert!(written.status.success(), "{session}: {}", stderr(&written));
        let read = yard.run(&[&["read", "--mark-read"], &caller[..]].concat());
        assert!(read.status.success(), "{session}: {}", stderr(&read));
        let act = &block(&document("read", &read), "n1")["version"]["act"]["by"].clone();
        assert_eq!(act, &json!({"host": WINDOW, "session": session}));
        let marked = yard.home_file("last-read.json");
        let marked = marked.as_object().unwrap().values().next().unwrap().clone();
        let mut own = json!({});
        own[format!("{WINDOW}~{session}")] = json!(2);
        assert_eq!(marked, own);
    }
}

#[test]
fn the_terminal_ui_gets_an_empty_reply_and_no_revision_marked_read() {
    let yard = Yard::new();
    yard.write("s2", ASK, &["--host", TERMINAL]);
    stopped(&yard);
    assert_eq!(reply(&yard, &terminal(&yard, "s2")), json!({}));
    assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
    let read = yard.read("s2", &["--host", TERMINAL]);
    assert_eq!(read["lastRead"], json!(null), "{read}");
}

#[test]
fn a_session_start_leaves_a_deliberate_stop_of_the_page_server_in_effect() {
    let yard = open();
    let paused = yard.home_file("paused.json");
    context(&yard, &window(&yard, "s2"));
    reply(&yard, &terminal(&yard, "s2"));
    assert_eq!(yard.home_file("paused.json"), paused);
    assert!(!yard.scratch.home().join(".yard/server.json").exists());
}

/// What the Agents Window is told where its tree uses Loft and its briefing cannot be had.
const UNAVAILABLE: &str = "Yard is unavailable.\n\
    Yard caller: --host grok-build --session=s2. Use these arguments for Yard commands.";

#[test]
fn where_the_briefing_fails_the_agent_keeps_its_caller_and_is_told_only_that_yard_is_unavailable() {
    let whole = json!({ "additional_context": UNAVAILABLE });
    // Yard Log that no one can read, in a tree that uses Loft by it and in one with `spec/` too.
    for (yard, branch) in [(Yard::new(), BRANCH), (Yard::with_spec(), "feature")] {
        yard.write("s1", ASK, &[]);
        stopped(&yard);
        let log = yard.folder(branch).join("yardlog.yaml");
        for broken in ["SECRET: [", "format: yardlog/2\nSECRET: 1\n", "\u{0}"] {
            fs::write(&log, broken).unwrap();
            assert_eq!(reply(&yard, &window(&yard, "s2")), whole, "{broken:?}");
            let output = run(&yard, &window(&yard, "s2"));
            assert_eq!(stderr(&output), "", "{broken:?}");
            assert_eq!(reply(&yard, &terminal(&yard, "s2")), json!({}));
        }
        assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
        // Once it can be read again, the caller it was given reads as itself.
        fs::remove_file(&log).unwrap();
        fs::remove_dir_all(yard.folder(branch)).unwrap();
        yard.write("s1", ASK, &[]);
        assert!(context(&yard, &window(&yard, "s2")).contains("Yard Log is open"));
    }
    // A specification outside any git repository has no Yard Log to read.
    let mut yard = Yard::with_spec();
    yard.git = GitScenario::outside_repository();
    stopped(&yard);
    assert_eq!(reply(&yard, &window(&yard, "s2")), whole);
    // Where nothing shows Loft, nothing is said, whatever git answers.
    let mut yard = Yard::new();
    yard.git = GitScenario::outside_repository();
    assert_eq!(reply(&yard, &window(&yard, "s2")), json!({}));
}

/// What an Agents Window agent is told where nothing could be kept of where it works.
const UNGUARDED: &str = "\nYard's guards are unavailable in this conversation, and `loft yard` can refuse its caller.\n\
    Yard caller: --host grok-build --session=s2.";

const COMMIT: Tool = Tool::Runs("git commit -m both");

/// A repository whose next commit holds `spec/` and code, which the guards refuse.
fn refusing() -> Yard {
    let mut yard = open();
    yard.git = yard.git.with("M ", "spec/a.yaml").with("M ", "src/a.rs");
    yard
}

#[test]
fn a_start_whose_directory_cannot_be_kept_tells_the_agents_window_that_guards_are_unavailable() {
    type Blocks = fn(&std::path::Path);
    let window = Client::Window;
    // Neither a lock nor a state that cannot be had is taken for one that is corrupt.
    let blocks: [Blocks; 2] = [
        |state| fs::create_dir_all(state.with_extension("lock")).unwrap(),
        |state| fs::create_dir_all(state.join("SECRET")).unwrap(),
    ];
    for block in blocks {
        let yard = refusing();
        let path = state_path(&yard, WINDOW, "s2");
        block(&path);
        let text = context(&yard, &window.start(&yard, "s2"));
        assert!(text.contains("Yard Log is open"), "{text}");
        assert!(text.contains(UNGUARDED), "{text}");
        assert!(!text.contains("SECRET"), "{text}");
        // Whose the conversation is was not kept, so no one is taken for its main agent.
        let read = yard.read("s2", &["--host", WINDOW]);
        assert_eq!(read["outcome"], "error", "{read}");
        let commit = window.begins(&yard, "s2", "one", COMMIT);
        assert_eq!(reply(&yard, &commit), window.allowed());
        assert!(path.with_extension("lock").is_dir() || path.join("SECRET").is_dir());
        assert_eq!(reply(&yard, &terminal(&yard, "s2")), json!({}));
        // Once it can be kept, the next start of the conversation is guarded.
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
        let text = context(&yard, &window.start(&yard, "s2"));
        assert!(!text.contains("guards are unavailable"), "{text}");
        window.refusal(&reply(&yard, &commit));
    }
}

#[test]
fn a_conversation_that_starts_again_where_its_directory_is_known_is_guarded_though_nothing_saves() {
    let window = Client::Window;
    let yard = refusing();
    reply(&yard, &window.start(&yard, "s2"));
    let lock = state_path(&yard, WINDOW, "s2").with_extension("lock");
    fs::remove_file(&lock).unwrap();
    fs::create_dir(&lock).unwrap();
    let text = context(&yard, &window.start(&yard, "s2"));
    assert!(!text.contains("guards are unavailable"), "{text}");
    window.refusal(&reply(&yard, &window.begins(&yard, "s2", "one", COMMIT)));
}

#[test]
fn a_start_recovers_what_still_reads_of_a_malformed_state_and_loses_no_event_that_waits() {
    for client in [Client::Window, Client::Terminal] {
        let yard = refusing();
        let host = client.host();
        let path = state_path(&yard, host, "s2");
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        // One field alone that does not read keeps the whole state from being read.
        let mut turnless = state(&yard, host, "s2");
        turnless["turn"] = json!("SECRET");
        let mut broken = state(&yard, host, "s2");
        broken["in_flight"] = broken["events"].clone();
        broken["dir"] = json!(3);
        broken["turn"] = json!("SECRET");
        broken["heads"] = json!({"SECRET": 1});
        for (malformed, waits) in [
            (turnless.to_string(), &["turn.start"][..]),
            (broken.to_string(), &["turn.start", "turn.start"][..]),
            (r#"{"dir": "SECRET", "events": [{"#.to_owned(), &[]),
            ("[3]".to_owned(), &[]),
        ] {
            fs::write(&path, malformed).unwrap();
            let commit = client.begins(&yard, "s2", "one", COMMIT);
            // Another hook leaves a state that does not read as it is.
            let before = fs::read(&path).unwrap();
            reply(&yard, &commit);
            assert_eq!(fs::read(&path).unwrap(), before);
            let started = reply(&yard, &client.start(&yard, "s2")).to_string();
            assert!(!started.contains("guards are unavailable"), "{started}");
            assert_eq!(told(&queued(&yard, host, "s2")), waits, "{client:?}");
            client.refusal(&reply(&yard, &commit));
            assert!(!fs::read_to_string(&path).unwrap().contains("SECRET"));
        }
    }
}

#[cfg(unix)]
#[test]
fn a_state_that_cannot_be_opened_is_reported_and_left_whole_where_it_could_be_replaced() {
    use std::os::unix::fs::PermissionsExt as _;
    let window = Client::Window;
    let yard = refusing();
    reply(&yard, &window.start(&yard, "s2"));
    reply(&yard, &window.prompt(&yard, "s2", "turn-one"));
    let path = state_path(&yard, WINDOW, "s2");
    let before = fs::read(&path).unwrap();
    let mode = |bits| fs::set_permissions(&path, fs::Permissions::from_mode(bits)).unwrap();
    mode(0o000);
    // A person who may read any file, as in some containers, has no such state.
    if fs::read(&path).is_ok() {
        return;
    }
    let text = context(&yard, &window.start(&yard, "s2"));
    assert!(text.contains(UNGUARDED), "{text}");
    mode(0o600);
    assert_eq!(fs::read(&path).unwrap(), before);
}

/// How many [`restarts`] there are.
const RESTARTS: usize = 9;

/// A start of the conversation that says it is a background agent's, or leaves open whose it is: by
/// what it leaves out, by an agent it does not name, or by another conversation it is part of.
pub(super) fn restarts(yard: &Yard) -> [Value; RESTARTS] {
    let more = |more: Value| merged(window(yard, "s2"), &more);
    [
        more(json!({"is_background_agent": true})),
        with(window(yard, "s2"), &[("is_background_agent", None)]),
        more(json!({"subagent_id": "w1", "is_background_agent": true})),
        more(json!({"subagent_id": null})),
        more(json!({"subagent_id": " "})),
        more(json!({"agent_id": 7})),
        more(json!({"subagent_type": "explorer"})),
        more(json!({"subagent_id": "w1", "parent_conversation_id": "another"})),
        more(json!({"subagent_id": "s2"})),
    ]
}

#[test]
fn a_restart_by_another_agent_ends_the_main_agent_s_trust_though_its_state_is_held() {
    let client = Client::Window;
    for at in 0..RESTARTS {
        let mut yard = refusing();
        // The test holds the state for as long as each hook tries for it, and no hook runs beside
        // another, so each gives up in its own time rather than the machine's.
        yard.clock = yard.clock.passing();
        let path = state_path(&yard, WINDOW, "s2");
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let waits = queued(&yard, WINDOW, "s2");
        assert_eq!(told(&waits), ["turn.start"]);
        let commit = client.begins(&yard, "s2", "one", COMMIT);
        let later = [
            (commit.clone(), client.allowed()),
            (
                client.prompt(&yard, "s2", "turn-two"),
                json!({"continue": true}),
            ),
            (client.stop(&yard, "s2", "turn-one"), json!({})),
        ];
        let no_one_s = |when: &str| {
            for (hook, passed) in &later {
                assert_eq!(&reply(&yard, hook), passed, "restart {at}, {when}");
            }
            assert_eq!(queued(&yard, WINDOW, "s2"), waits, "restart {at}, {when}");
        };
        let held = loft_ports::lock::lock(&path.with_extension("lock")).unwrap();
        assert_eq!(reply(&yard, &restarts(&yard)[at]), json!({}));
        no_one_s("the state is held");
        drop(held);
        no_one_s("the state is free again");
        // Only a start that says it is the main agent's brings the guards back.
        let text = context(&yard, &client.start(&yard, "s2"));
        assert!(!text.contains("guards are unavailable"), "{text}");
        assert_eq!(queued(&yard, WINDOW, "s2"), waits);
        client.refusal(&reply(&yard, &commit));
        assert_eq!(told(&queued(&yard, WINDOW, "s2"))[0], "turn.start");
        // It does so where the state it finds is held, too.
        let held = loft_ports::lock::lock(&path.with_extension("lock")).unwrap();
        reply(&yard, &restarts(&yard)[at]);
        assert_eq!(reply(&yard, &commit), client.allowed());
        let text = context(&yard, &client.start(&yard, "s2"));
        assert!(!text.contains("guards are unavailable"), "{text}");
        client.refusal(&reply(&yard, &commit));
        drop(held);
    }
}

#[cfg(unix)]
#[test]
fn a_restart_that_cannot_end_the_main_agent_s_trust_fails_and_says_so() {
    use std::os::unix::fs::PermissionsExt as _;
    let client = Client::Window;
    for at in 0..RESTARTS {
        let yard = refusing();
        let path = state_path(&yard, WINDOW, "s2");
        reply(&yard, &client.start(&yard, "s2"));
        let before = fs::read(&path).unwrap();
        let set = |path: &std::path::Path, bits| {
            fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
        };
        // A state that cannot be read may still name the main agent once it can.
        set(&path, 0o000);
        let unreadable = fs::read(&path).is_err();
        assert_eq!(reply(&yard, &restarts(&yard)[at]), json!({}));
        set(&path, 0o600);
        let commit = client.begins(&yard, "s2", "one", COMMIT);
        assert_eq!(reply(&yard, &commit), client.allowed(), "restart {at}");
        reply(&yard, &client.start(&yard, "s2"));
        // Nothing can be written: a person who may write anywhere has no such directory.
        let dir = path.parent().unwrap();
        set(dir, 0o500);
        if unreadable {
            let output = run(&yard, &restarts(&yard)[at]);
            assert_eq!(output.status.code(), Some(1), "restart {at}");
            let error = &document("hook", &output)["errors"][0]["message"];
            assert_eq!(
                error,
                "the hook cannot record that the conversation is another agent's"
            );
        }
        set(dir, 0o700);
        assert_eq!(fs::read(&path).unwrap(), before, "restart {at}");
    }
}

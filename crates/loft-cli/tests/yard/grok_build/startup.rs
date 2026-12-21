//! What a session start gives each client's agent: the Agents Window its briefing, read as its
//! own caller, and the Terminal UI nothing; and what it leaves unsaid, that the session is alive.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{TERMINAL, WINDOW, context, reply, run, terminal, window};
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{ASK, BRANCH, Yard, block, document, until_leased, wait};

#[test]
fn the_agents_window_is_briefed_as_a_marked_read_would_brief_its_caller() {
    let hooked = Yard::new();
    let by_hand = Yard::new();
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
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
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
    let before = snapshot(&yard.scratch.home().join(".yard"));
    assert_eq!(reply(&yard, &terminal(&yard, "s2")), json!({}));
    assert_eq!(snapshot(&yard.scratch.home().join(".yard")), before);
    assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
}

#[test]
fn a_session_start_leaves_a_deliberate_stop_of_the_page_server_in_effect() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let stopped = yard.run(&["stop"]);
    assert!(stopped.status.success(), "{}", stderr(&stopped));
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
    assert_eq!(reply(&yard, &window(&yard, "s2")), whole);
    // Where nothing shows Loft, nothing is said, whatever git answers.
    let mut yard = Yard::new();
    yard.git = GitScenario::outside_repository();
    assert_eq!(reply(&yard, &window(&yard, "s2")), json!({}));
}

#[test]
fn a_start_is_no_sign_of_life_so_another_host_can_take_up_a_question_no_wait_holds() {
    let another = ["--host", "another-host", "--timeout", "0"];
    for (host, start) in [
        (WINDOW, window as fn(&Yard, &str) -> Value),
        (TERMINAL, terminal),
    ] {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        reply(&yard, &start(&yard, "s2"));
        assert!(!yard.scratch.home().join(".yard/sessions.json").exists());
        let ask = ASK.replace("shape", "own").replace("q1", "q2");
        let sent = yard.write("s2", &ask, &["--host", host, "--send"]);
        let key = sent["submission"].as_str().unwrap();
        // While the sender waits, its lease keeps the question its own.
        let mut waiting = yard.spawn(&[
            "wait",
            "--host",
            host,
            "--session",
            "s2",
            "--submission",
            key,
            "--timeout",
            "60",
        ]);
        until_leased(&yard, key);
        let (code, held) = wait(&yard, "s3", key, &another);
        waiting.kill().unwrap();
        waiting.wait().unwrap();
        assert_eq!(code, Some(1), "{host}: {held}");
        assert_eq!(held["errors"][0]["kind"], "leased", "{host}: {held}");
        // Between waits nothing says that the sender is still there.
        let (code, taken) = wait(&yard, "s3", key, &another);
        assert_eq!(code, Some(0), "{host}: {taken}");
        assert_eq!(taken["takenUp"], true, "{host}");
    }
}

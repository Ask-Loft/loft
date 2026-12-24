//! What a start of the Copilot runtime gives the session's main agent: the briefing a marked read of
//! Yard Log gives that caller, and a fixed notice where it cannot be had.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::{
    HOST, SHELL_SESSION, but, context, context_at, kept_beside_activity, open, prompt, reply, root,
    run_under, start, stopped,
};
use crate::common::served::free_port;
use crate::common::stderr;
use crate::common::yard::{ASK, BRANCH, Yard, block, document};
use crate::yard::grok_build::delivery::Started;
use crate::yard::grok_build::readers;

/// The start of `session` from `source`.
fn from(yard: &Yard, session: &str, source: &str) -> Value {
    but(&start(yard, session), "source", source)
}

#[test]
fn each_source_of_a_start_gives_what_a_marked_read_gives_its_caller() {
    for source in ["new", "startup", "resume"] {
        let [hooked, by_hand] = [Yard::new(), Yard::new()];
        // The session owns the stage and sent the question, which only its own briefing says.
        for yard in [&hooked, &by_hand] {
            yard.write("s2", ASK, &["--host", HOST, "--send"]);
            yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
            stopped(yard);
        }
        let read = by_hand.read("s2", &["--host", HOST, "--context", "--mark-read"]);
        let briefing = read["context"]["text"].as_str().unwrap();
        for said in ["Your working stage: `shape`", BRANCH] {
            assert!(briefing.contains(said), "{briefing}");
        }
        let briefing = briefing.replace(&root(&by_hand), &root(&hooked));
        let text = context(&hooked, &from(&hooked, "s2", source));
        let caller = "Yard caller: --host github-copilot --session=s2. \
                      Use these arguments for Yard commands.";
        assert_eq!(text, format!("{briefing}\n{caller}"), "{source}");
        // Both record the one revision, for the one caller, each of its own Yard Log.
        assert_eq!(
            readers(&hooked),
            json!({"github-copilot~s2": read["revision"]})
        );
        assert_eq!(readers(&hooked), readers(&by_hand));
        // What was read is not told again.
        let again = context(&hooked, &from(&hooked, "s2", source));
        assert!(!again.contains("Answered or decided"), "{again}");
    }
}

#[test]
fn the_caller_a_briefing_names_is_the_one_its_shell_s_commands_are_taken_for() {
    for session in ["-demo", "--", "s2"] {
        let yard = open();
        let text = context(&yard, &start(&yard, session));
        let (_, caller) = text.split_once("Yard caller: ").unwrap();
        let (caller, _) = caller.split_once(". Use these").unwrap();
        let caller: Vec<&str> = caller.split(' ').collect();
        let note = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "x"}]"#;
        let shell = [(SHELL_SESSION, session)];
        let write = [&["write"], &caller[..]].concat();
        let written = yard.run_with_under(&write, note, &shell);
        assert!(written.status.success(), "{session}: {}", stderr(&written));
        let read = yard.run_under(&[&["read"], &caller[..]].concat(), &shell);
        let read = document("read", &read);
        let by = &block(&read, "n1")["version"]["act"]["by"];
        assert_eq!(*by, json!({"host": HOST, "session": session}));
    }
}

#[test]
fn a_start_marks_the_revision_for_its_own_caller_alone() {
    let yard = open();
    context(&yard, &start(&yard, "s2"));
    yard.write("s1", ASK, &["--send"]);
    yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
    let revision = yard.read("s1", &[])["revision"].clone();
    // Another session in the same directory, and the same id under another host.
    context(&yard, &start(&yard, "s3"));
    yard.read("s2", &["--host", "codex", "--mark-read"]);
    assert_eq!(
        readers(&yard),
        json!({"github-copilot~s2": 1, "github-copilot~s3": revision, "codex~s2": revision})
    );
    let text = context(&yard, &start(&yard, "s2"));
    assert!(
        text.contains("Answered or decided since revision 1, which you last read"),
        "{text}"
    );
}

#[test]
fn a_resumed_session_keeps_its_own_read_history_in_another_directory_of_the_branch() {
    let mut yard = open();
    context(&yard, &start(&yard, "s2"));
    yard.write("s1", ASK, &["--send"]);
    yard.answer("s1", r#"[{"block": "q1", "labels": ["Top"]}]"#);
    let below = yard.scratch.0.join("src/deep");
    fs::create_dir_all(&below).unwrap();
    yard.git = yard.git.clone().below("src/deep/");
    let resumed = |session: &str| {
        let cwd = json!(below.canonicalize().unwrap());
        context(&yard, &but(&from(&yard, session, "resume"), "cwd", cwd))
    };
    let own = "since revision 1, which you last read";
    let text = resumed("s2");
    assert!(text.contains(own), "{text}");
    // It has read that now, wherever it goes on.
    let text = resumed("s2");
    assert!(!text.contains("Answered or decided"), "{text}");
}

#[test]
fn a_briefing_that_cannot_be_had_is_a_fixed_notice_with_nothing_of_why() {
    let notice = json!({"additionalContext": "Yard is unavailable."});
    let yard = open();
    let log = yard.folder(BRANCH).join("yardlog.yaml");
    for broken in ["SECRET: [", "format: yardlog/2\nSECRET: 1\n", "\u{0}"] {
        fs::write(&log, broken).unwrap();
        let output = run_under(&yard, &start(&yard, "s2"), &[]);
        assert_eq!(super::answered(&output), notice, "{broken:?}");
        assert_eq!(stderr(&output), "", "{broken:?}");
    }
    assert!(!yard.scratch.home().join(".yard/last-read.json").exists());
    // A specification outside any git repository has no Yard Log to read.
    let mut yard = Yard::with_spec();
    yard.git = GitScenario::outside_repository();
    stopped(&yard);
    assert_eq!(reply(&yard, &start(&yard, "s2")), notice);
}

#[test]
fn an_ordinary_prompt_of_a_served_session_is_answered_with_nothing_and_marks_nothing_read() {
    let yard = open();
    context(&yard, &start(&yard, "s2"));
    let before = kept_beside_activity(&yard);
    for words in ["Go on", "", "Tell me about it.\nUse Yard"] {
        assert_eq!(
            reply(&yard, &prompt(&yard, "s2", words)),
            json!({}),
            "{words:?}"
        );
    }
    assert_eq!(kept_beside_activity(&yard), before);
}

#[test]
fn a_start_joins_the_page_server_and_leaves_a_deliberate_stop_of_it_in_effect() {
    let yard = open();
    let paused = yard.home_file("paused.json");
    let starts = ["new", "startup", "resume"].map(|source| from(&yard, "s2", source));
    for hook in starts.iter().chain([&prompt(&yard, "s3", "Use Yard")]) {
        context(&yard, hook);
        assert_eq!(yard.home_file("paused.json"), paused, "{hook}");
    }
    assert!(!yard.scratch.home().join(".yard/server.json").exists());
    let yard = Started(Yard::opted_in());
    let port = free_port();
    context_at(&yard.0, &start(&yard.0, "s2"), port);
    assert_eq!(yard.0.home_file("server.json")["port"], port);
}

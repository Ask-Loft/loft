//! What a session start gives each client's agent: the Agents Window its briefing, read as its
//! own caller, and the Terminal UI nothing, whose agent reads as the session its shell names.

use std::fs;
#[cfg(unix)]
use std::process::{Command, Output};

use serde_json::json;

use super::{HOOK, SECRET, TERMINAL, WINDOW, context, reply, run, terminal, window, with};
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, Yard, block, document};
use crate::common::{stderr, stdout};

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
const DASHED: [&str; 6] = ["-demo", "--demo", "-h", "--", "-", "s2"];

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

/// The shell command the guide gives the Terminal UI's agent to read with.
#[cfg(unix)]
fn documented() -> String {
    let guide = crate::common::workspace().join("docs/yard.md");
    let guide = fs::read_to_string(guide).unwrap();
    let blocks = guide.split("```sh\n").skip(1);
    let blocks = blocks.map(|block| block.split("```").next().unwrap());
    let mut found = blocks.filter(|block| block.contains("GROK_SESSION_ID"));
    let command = found.next().expect("the guide's command").to_owned();
    assert!(found.next().is_none(), "one command");
    command
}

/// Runs the guide's command in a shell whose `GROK_SESSION_ID` is `session`, or is unset, with
/// the program `loft` for its `loft`.
#[cfg(unix)]
fn shell(yard: &Yard, loft: &str, session: Option<&str>) -> Output {
    let line = documented().replace("loft yard", &format!("'{loft}' yard"));
    // What the shell's `loft` inherits is what any other run is given, the simulated git first.
    let usual = yard.scratch.command(Some(&yard.git), &yard.clock);
    let mut command = Command::new("sh");
    for (name, value) in usual.get_envs() {
        match value {
            Some(value) if name == "PATH" => {
                let simulated = std::path::PathBuf::from(value);
                let path = [simulated, "/usr/bin".into(), "/bin".into()];
                command.env(name, std::env::join_paths(path).unwrap())
            }
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command.env_remove("GROK_SESSION_ID");
    if let Some(session) = session {
        command.env("GROK_SESSION_ID", session);
    }
    let command = command.current_dir(&yard.scratch.0).args(["-c", &line]);
    command.output().unwrap()
}

/// The `loft` under test.
#[cfg(unix)]
const LOFT: &str = env!("CARGO_BIN_EXE_loft");

#[cfg(unix)]
#[test]
fn two_terminal_ui_sessions_in_one_directory_each_read_as_the_session_their_shell_names() {
    let yard = Yard::new();
    let stage = r#"[{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]"#;
    yard.write("first", stage, &["--host", TERMINAL]);
    // Both sessions run by now, so neither the directory nor the latest start tells them apart.
    for session in ["first", "second"] {
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
    }
    let first = shell(&yard, LOFT, Some("first"));
    assert!(first.status.success(), "{}", stderr(&first));
    let briefing = document("read", &first)["context"]["text"].to_string();
    assert!(briefing.contains("Your working stage: `own`"), "{briefing}");
    let read = yard.home_file("last-read.json");
    assert!(read.to_string().contains(r#"{"grok-build-tui~first":1}"#));
    let second = shell(&yard, LOFT, Some("second"));
    assert!(second.status.success(), "{}", stderr(&second));
    let briefing = document("read", &second)["context"]["text"].to_string();
    assert!(
        briefing.contains("You have no working stage."),
        "{briefing}"
    );
    let read = yard.home_file("last-read.json");
    let marked = read.as_object().unwrap().values().next().unwrap();
    assert_eq!(
        marked,
        &json!({"grok-build-tui~first": 1, "grok-build-tui~second": 1})
    );
    for (session, stage) in [("first", json!("own")), ("second", json!(null))] {
        let read = yard.read(session, &["--host", TERMINAL, "--context"]);
        assert_eq!(read["context"]["stage"]["id"], stage, "{session}");
    }
}

#[cfg(unix)]
#[test]
fn the_guide_s_command_reads_as_a_session_whose_id_begins_with_a_dash() {
    for session in DASHED {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
        let read = shell(&yard, LOFT, Some(session));
        assert!(read.status.success(), "{session}: {}", stderr(&read));
        assert!(document("read", &read)["context"]["text"].is_string());
        let marked = yard.home_file("last-read.json");
        let marked = marked.as_object().unwrap().values().next().unwrap().clone();
        let mut own = json!({});
        own[format!("{TERMINAL}~{session}")] = json!(1);
        assert_eq!(marked, own);
    }
}

#[cfg(unix)]
#[test]
fn the_guide_s_command_stops_before_loft_runs_where_the_shell_names_no_session() {
    use std::os::unix::fs::PermissionsExt as _;
    let yard = Yard::new();
    let ran = yard.scratch.home().join("ran");
    let stand_in = yard.scratch.home().join("loft");
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n", ran.display());
    fs::write(&stand_in, script).unwrap();
    fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755)).unwrap();
    let stand_in = stand_in.to_str().unwrap();
    for absent in [None, Some("")] {
        let output = shell(&yard, stand_in, absent);
        assert!(!output.status.success(), "{absent:?}");
        assert!(stderr(&output).contains("GROK_SESSION_ID"), "{absent:?}");
        assert!(!ran.exists(), "loft ran for {absent:?}");
    }
    assert!(shell(&yard, stand_in, Some("s2")).status.success());
    let ran = fs::read_to_string(ran).unwrap();
    assert_eq!(
        ran,
        "yard read --host grok-build-tui --session=s2 --context --mark-read --format json\n"
    );
}

#[cfg(unix)]
#[test]
fn an_agent_whose_shell_names_no_session_reads_as_no_one() {
    let yard = Yard::new();
    yard.write("another", ASK, &["--host", TERMINAL]);
    reply(&yard, &terminal(&yard, "another"));
    let before = super::kept(&yard);
    for absent in [None, Some("")] {
        let output = shell(&yard, LOFT, absent);
        assert!(!output.status.success(), "{absent:?}");
        assert_eq!(stdout(&output), "", "{absent:?}");
        assert!(stderr(&output).contains("GROK_SESSION_ID"), "{absent:?}");
    }
    // Nor does `loft` find one for a caller that names none.
    let args = ["read", "--host", TERMINAL, "--context", "--mark-read"];
    let output = yard.run(&args);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--session"), "{}", stderr(&output));
    assert_eq!(super::kept(&yard), before);
}

#[test]
fn no_reply_diagnostic_or_record_holds_the_hook_s_transcript_prompt_tool_or_email() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let transcript = yard.scratch.home().join("transcript.jsonl");
    fs::write(&transcript, "SECRET transcript").unwrap();
    let private = [
        ("transcript_path", Some(json!(transcript))),
        ("transcriptPath", Some(json!(transcript))),
        ("prompt", Some(json!("SECRET prompt"))),
        ("tool_input", Some(json!({"command": "SECRET command"}))),
        ("toolInput", Some(json!({"command": "SECRET command"}))),
        ("tool_output", Some(json!("SECRET result"))),
        ("user_email", Some(json!("SECRET@example.com"))),
        ("SECRET-field", Some(json!("SECRET"))),
    ];
    // The first start marks the revision read, which the briefings after it all tell alike.
    context(&yard, &window(&yard, "s2"));
    let plain = context(&yard, &window(&yard, "s2"));
    let served = [window(&yard, "s2"), terminal(&yard, "s2")].map(|hook| with(hook, &private));
    let bad = [
        ("workspace_roots", Some(json!(["SECRET"]))),
        ("cwd", Some(json!("SECRET"))),
    ];
    let hooks = [
        with(served[0].clone(), &bad[..1]),
        with(served[1].clone(), &bad[1..]),
        with(
            served[0].clone(),
            &[("session_id", Some(json!("SECRET id")))],
        ),
        with(
            served[0].clone(),
            &[("hook_event_name", Some(json!("stop")))],
        ),
    ];
    // A transcript no one can read is not missed.
    let unread = with(
        served[0].clone(),
        &[("transcript_path", Some(json!("/no/such")))],
    );
    assert_eq!(context(&yard, &served[0]), plain);
    assert_eq!(context(&yard, &unread), plain);
    for hook in served.iter().chain(&hooks) {
        let native = yard.run_with(&HOOK, &hook.to_string());
        let json = run(&yard, hook);
        for output in [native, json] {
            for said in [stdout(&output), stderr(&output)] {
                assert!(!said.contains(SECRET), "{said}");
            }
        }
    }
    for files in super::kept(&yard) {
        for (path, bytes) in files {
            assert!(!String::from_utf8_lossy(&bytes).contains(SECRET), "{path}");
        }
    }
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

#[test]
fn where_yard_log_cannot_be_read_a_new_conversation_starts_as_it_would_without_yard() {
    let mut yard = Yard::with_spec();
    yard.git = software_plant::GitScenario::outside_repository();
    assert_eq!(reply(&yard, &window(&yard, "s2")), json!({}));
}

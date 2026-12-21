//! The guide's way for a Terminal UI agent to read Yard Log at its start, run as the agent runs
//! it: the first command, whose JSON the agent reads, and the second only where the first says
//! that the tree uses Loft. Each runs in a shell that names the session, or names none.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

use super::{TERMINAL, kept, open, reply, stopped, terminal};
use crate::common::yard::{ASK, Yard, document};
use crate::common::{stderr, stdout, workspace};

/// The `loft` under test.
const LOFT: &str = env!("CARGO_BIN_EXE_loft");

/// The guide's two commands, in their order: what asks whether the tree uses Loft, and the read.
fn documented() -> [String; 2] {
    let guide = fs::read_to_string(workspace().join("docs/yard.md")).unwrap();
    let blocks = guide.split("```sh\n").skip(1);
    let blocks = blocks.map(|block| block.split("```").next().unwrap());
    let found = blocks.filter(|block| block.contains("GROK_SESSION_ID"));
    let found: Vec<String> = found.map(str::to_owned).collect();
    let [asks, reads] = <[String; 2]>::try_from(found).expect("the guide's two commands");
    assert!(asks.contains("loft yard protocol "), "{asks}");
    assert!(reads.contains("loft yard read "), "{reads}");
    [asks, reads]
}

/// A shell that runs `line`, whose `GROK_SESSION_ID` is `session`, or is unset, with the program
/// `loft` for its `loft`.
fn terminal_shell(yard: &Yard, loft: &str, line: &str, session: Option<&str>) -> Command {
    let line = line.replace("loft yard", &format!("'{loft}' yard"));
    // What the shell's `loft` inherits is what any other run is given, the simulated git first.
    let usual = yard.scratch.command(Some(&yard.git), &yard.clock);
    let mut command = Command::new("sh");
    for (name, value) in usual.get_envs() {
        match value {
            Some(value) if name == "PATH" => {
                let path = [PathBuf::from(value), "/usr/bin".into(), "/bin".into()];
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
    command.current_dir(&yard.scratch.0).args(["-c", &line]);
    command
}

/// Runs `line` in a [`terminal_shell`].
fn shell(yard: &Yard, loft: &str, line: &str, session: Option<&str>) -> Output {
    terminal_shell(yard, loft, line, session).output().unwrap()
}

/// Whether the agent that ran the guide's first command goes on to its second.
fn goes_on(asked: &Output) -> bool {
    let report = serde_json::from_slice::<Value>(&asked.stdout).unwrap_or_default();
    asked.status.success() && report["workingTree"]["usesLoft"] == json!(true)
}

/// What the guide's first command gives, and its second where the agent, which reads the first
/// one's JSON, goes on to run it.
fn follow(yard: &Yard, loft: &str, session: Option<&str>) -> (Output, Option<Output>) {
    let [asks, reads] = documented();
    let asked = shell(yard, loft, &asks, session);
    let read = goes_on(&asked).then(|| shell(yard, loft, &reads, session));
    (asked, read)
}

/// The briefing `session` reads by the guide.
fn briefed(yard: &Yard, session: &str) -> String {
    let (asked, read) = follow(yard, LOFT, Some(session));
    document("protocol", &asked);
    let read = read.unwrap_or_else(|| panic!("{session}: {}", stdout(&asked)));
    assert!(read.status.success(), "{session}: {}", stderr(&read));
    let read = document("read", &read);
    read["context"]["text"].as_str().unwrap().to_owned()
}

/// The callers whose reads of the one Yard Log are recorded, each with its revision.
fn readers(yard: &Yard) -> Value {
    let read = yard.home_file("last-read.json");
    let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
    assert_eq!(logs.len(), 1, "{read}");
    logs[0].clone()
}

/// A program in place of `loft` that records its arguments, prints `says` and exits with `code`;
/// and the file it records them in, which is there only once it ran.
fn stand_in(yard: &Yard, says: &str, code: u8) -> (String, PathBuf) {
    let home = yard.scratch.home();
    let (program, ran) = (home.join("loft"), home.join("ran"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nprintf '%s\\n' '{says}'\nexit {code}\n",
        ran.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program.display().to_string(), ran)
}

#[test]
fn two_terminal_ui_sessions_in_one_directory_each_read_as_the_session_their_shell_names() {
    let yard = Yard::new();
    let stage = r#"[{"id": "own", "kind": "stage", "title": "Own", "status": "active"}]"#;
    yard.write("first", stage, &["--host", TERMINAL]);
    stopped(&yard);
    // Both sessions run by now, so neither the directory nor the latest start tells them apart.
    for session in ["first", "second"] {
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
    }
    // Each command of the one runs beside the same command of the other.
    let beside = |line: &str| {
        let both = ["first", "second"].map(|session| {
            let mut shell = terminal_shell(&yard, LOFT, line, Some(session));
            shell.stdout(Stdio::piped()).stderr(Stdio::piped());
            shell.spawn().unwrap()
        });
        both.map(|shell| shell.wait_with_output().unwrap())
    };
    let [asks, reads] = documented();
    assert!(beside(&asks).iter().all(goes_on));
    let [first, second] = beside(&reads).map(|read| {
        assert!(read.status.success(), "{}", stderr(&read));
        document("read", &read)["context"]["text"].to_string()
    });
    assert!(first.contains("Your working stage: `own`"), "{first}");
    assert!(second.contains("You have no working stage."), "{second}");
    let both = json!({"grok-build-tui~first": 1, "grok-build-tui~second": 1});
    assert_eq!(readers(&yard), both);
    for (session, stage) in [("first", json!("own")), ("second", json!(null))] {
        let read = yard.read(session, &["--host", TERMINAL, "--context"]);
        assert_eq!(read["context"]["stage"]["id"], stage, "{session}");
    }
}

#[test]
fn the_guide_s_commands_name_a_session_whose_id_begins_with_a_dash() {
    for session in super::startup::DASHED {
        let yard = open();
        assert_eq!(reply(&yard, &terminal(&yard, session)), json!({}));
        assert!(briefed(&yard, session).contains("Yard Log is open"));
        let mut own = json!({});
        own[format!("{TERMINAL}~{session}")] = json!(1);
        assert_eq!(readers(&yard), own);
    }
}

#[test]
fn an_agent_in_a_tree_turned_on_before_its_first_yard_log_reads_that_there_is_none() {
    let yard = Yard::opted_in();
    assert!(briefed(&yard, "s2").contains("no Yard Log yet"));
}

#[test]
fn in_a_tree_that_does_not_use_loft_the_agent_stops_at_the_first_command_and_leaves_nothing() {
    let yard = Yard::new();
    let machine = yard.scratch.home().join(".yard");
    let git = yard.scratch.0.join(".git");
    let before = kept(&yard);
    let (asked, read) = follow(&yard, LOFT, Some("s2"));
    assert_eq!(
        document("protocol", &asked)["workingTree"],
        json!({"usesLoft": false})
    );
    assert!(read.is_none(), "the agent read Yard Log");
    assert_eq!(kept(&yard), before);
    assert!(!machine.exists() && !git.exists());
    // The read by itself is what leaves files behind there.
    let read = shell(&yard, LOFT, &documented()[1], Some("s2"));
    assert!(read.status.success(), "{}", stderr(&read));
    assert!(machine.exists() || git.exists());
}

#[test]
fn the_agent_reads_nothing_unless_the_first_command_succeeds_and_says_true() {
    let yard = Yard::new();
    for (says, code) in [
        (r#"{"workingTree": {"usesLoft": true}}"#, 1),
        (r#"{"workingTree": {"usesLoft": false}}"#, 0),
        (r#"{"workingTree": {"usesLoft": "true"}}"#, 0),
        (r#"{"workingTree": {}}"#, 0),
        (r#"{"outcome": "error"}"#, 1),
        ("usesLoft: true", 0),
        ("", 0),
    ] {
        let (loft, ran) = stand_in(&yard, says, code);
        let (_, read) = follow(&yard, &loft, Some("s2"));
        assert!(read.is_none(), "{says} {code}");
        let asked = "yard protocol --host grok-build-tui --session=s2 --format json\n";
        assert_eq!(fs::read_to_string(&ran).unwrap(), asked, "{says} {code}");
        fs::remove_file(ran).unwrap();
    }
    let (loft, ran) = stand_in(&yard, r#"{"workingTree": {"usesLoft": true}}"#, 0);
    assert!(follow(&yard, &loft, Some("s2")).1.is_some());
    assert_eq!(
        fs::read_to_string(ran).unwrap(),
        "yard protocol --host grok-build-tui --session=s2 --format json\n\
         yard read --host grok-build-tui --session=s2 --context --mark-read --format json\n"
    );
}

#[test]
fn each_of_the_guide_s_commands_stops_before_loft_runs_where_the_shell_names_no_session() {
    let yard = Yard::new();
    let (loft, ran) = stand_in(&yard, r#"{"workingTree": {"usesLoft": true}}"#, 0);
    for line in documented() {
        for absent in [None, Some("")] {
            let output = shell(&yard, &loft, &line, absent);
            assert!(!output.status.success(), "{line} {absent:?}");
            assert_eq!(stdout(&output), "", "{line} {absent:?}");
            assert!(stderr(&output).contains("GROK_SESSION_ID"), "{line}");
            assert!(!ran.exists(), "loft ran for {absent:?}: {line}");
        }
        assert!(shell(&yard, &loft, &line, Some("s2")).status.success());
        fs::remove_file(&ran).unwrap();
    }
}

#[test]
fn an_agent_whose_shell_names_no_session_reads_as_no_one() {
    let yard = Yard::new();
    yard.write("another", ASK, &["--host", TERMINAL]);
    stopped(&yard);
    reply(&yard, &terminal(&yard, "another"));
    let before = kept(&yard);
    for absent in [None, Some("")] {
        let (asked, read) = follow(&yard, LOFT, absent);
        assert!(!asked.status.success() && read.is_none(), "{absent:?}");
        // Even an agent that goes on regardless is stopped by the second command's own check.
        let read = shell(&yard, LOFT, &documented()[1], absent);
        assert!(!read.status.success(), "{absent:?}");
    }
    // Nor does `loft` find one for a caller that names none.
    let args = ["read", "--host", TERMINAL, "--context", "--mark-read"];
    let output = yard.run(&args);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--session"), "{}", stderr(&output));
    assert_eq!(kept(&yard), before);
}

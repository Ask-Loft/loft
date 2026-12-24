//! The Agents Window's callers that `loft yard` takes: those whose start in the foreground its hook
//! recorded, until the conversation ends or starts again as another agent's. Every other id is
//! refused before anything of Yard is read or changed for it.

use std::fs;
use std::process::Output;

use loft_ports::lock;
use serde_json::{Value, json};

use super::super::activity::key;
use super::super::native::{Client, Tool};
use super::super::{
    CODE, COMMIT, TERMINAL, WINDOW, begun, context, kept, open, reply, root, state_path, stopped,
    window,
};
use crate::common::yard::{BRANCH, Yard, block, document, name_server, send};
use crate::common::{Scratch, stderr, stdout};

const CLIENT: Client = Client::Window;

/// Runs `loft yard` with `args`, `input` standing for the path of a file that holds a batch.
pub(super) fn command(yard: &Yard, args: &[&str], host: &str, session: &str) -> Output {
    command_under(yard, args, (host, session), &[])
}

/// [`command`] for the caller `host` and `session`, with `variables` set in its environment.
pub fn command_under(
    yard: &Yard,
    args: &[&str],
    (host, session): (&str, &str),
    variables: &[(&str, &str)],
) -> Output {
    let session = format!("--session={session}");
    let args = [args, &["--host", host, &session]].concat();
    match args[0] {
        "write" => yard.run_with_under(&args, NOTE, variables),
        "answer" => {
            let answers = r#"[{"block": "q1", "labels": ["Top"]}]"#;
            yard.run_with_under(&args, answers, variables)
        }
        _ => yard.run_under(&args, variables),
    }
}

const NOTE: &str = r#"[{"id": "n1", "kind": "note", "stage": "shape", "markdown": "x"},
    {"id": "step", "kind": "task", "stage": "shape", "title": "Step", "state": "active"}]"#;

/// Each command of an Assembly that takes a caller: `assembly check` alone takes none.
const ASSEMBLY: [&[&str]; 7] = [
    &["assembly", "start"],
    &["assembly", "back", "--to", "order", "--reason", "Why"],
    &["assembly", "pause"],
    &["assembly", "resume"],
    &["assembly", "run", "--command", "cargo test"],
    &[
        "assembly",
        "pr",
        "--url",
        "https://example.com/pull/7",
        "--number",
        "7",
        "--state",
        "open",
    ],
    &["assembly", "brief"],
];

/// Each command that takes a caller, in each way that would read, record or start something for
/// it, with `submission` for the one it waits on.
pub fn commands(submission: &str) -> Vec<Vec<&str>> {
    let child = ["--agent", "w1", "--agent-type", "worker"];
    let whole: [&[&str]; 20] = [
        &["protocol"],
        &["read"],
        &["read", "--mark-read"],
        &["read", "--mark-read", "--context"],
        &["read", "--tree", "."],
        &["read", "--mark-read", "--tree", "no-such-directory"],
        &["write"],
        &["write", "--send", "--based-on", "1"],
        &["task", "step", "--state", "done"],
        &["task", "step", "--state", "done", "--mirror"],
        &["task", "--release"],
        &[
            "wait",
            "--heartbeat",
            "--timeout",
            "0",
            "--submission",
            submission,
        ],
        &["wait", "--submission", "no-key"],
        &["withdraw", "--submission", submission],
        &["answer"],
        &["close"],
        &["published", "--branch", BRANCH],
        &["continue", "--from", "s1"],
        &["serve", "--background", "--tree", "."],
        &["serve", "--join", "--background"],
    ];
    let whole = whole.iter().chain(&ASSEMBLY);
    let mut commands: Vec<Vec<&str>> = whole.map(|args| args.to_vec()).collect();
    // A subagent is one of its session, and no way around it.
    for args in [
        &["read", "--mark-read"][..],
        &["write"],
        &["task", "--release"],
        &["assembly", "pause"],
    ] {
        commands.push([args, &child].concat());
    }
    commands
}

/// Asserts that `output` is the refusal of `args` for want of a recorded start: the command's own
/// error document, which says what to do and names no way around it.
pub(super) fn assert_refused(args: &[&str], output: &Output) {
    let words = [
        "no recorded start",
        "Do not run another Yard command or try another ID",
        "new conversation in the Agents Window",
    ];
    assert_refused_with(args, output, &words);
}

/// Asserts that `output` is the command's own error document for `args`, and says each of `words`.
pub fn assert_refused_with(args: &[&str], output: &Output, words: &[&str]) {
    assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
    let name = match args {
        ["assembly", action, ..] => format!("assembly-{action}"),
        _ => args[0].to_owned(),
    };
    let refused = document(&name, output);
    assert_eq!(refused["outcome"], "error", "{args:?}: {refused}");
    let errors = refused["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{args:?}: {refused}");
    let message = errors[0]["message"].as_str().unwrap();
    for said in words {
        assert!(message.contains(said), "{args:?}: {message}");
    }
    assert!(stderr(output).contains(message), "{args:?}");
}

/// Whether `session` of the Agents Window is taken for a caller, by a marked read.
pub fn taken(yard: &Yard, session: &str) -> bool {
    let args = ["read", "--mark-read"];
    let output = command(yard, &args, WINDOW, session);
    if !output.status.success() {
        assert_refused(&args, &output);
    }
    output.status.success()
}

/// The branch's Yard Log, open, with a submission of session `s1` and no page server.
pub fn asked() -> (Yard, String) {
    let yard = Yard::new();
    let submission = send(&yard, "s1");
    stopped(&yard);
    (yard, submission)
}

#[test]
fn a_stage_key_a_log_key_and_a_revision_read_before_make_no_caller_of_any_command() {
    let (yard, submission) = asked();
    let read = yard.read("s1", &["--mark-read"]);
    let stage = read["stages"][0]["key"].as_str().unwrap();
    let log = read["yardLog"]["key"].as_str().unwrap();
    // As an earlier `loft` left the machine's files once an agent had read and written as a stage.
    let home = yard.scratch.home().join(".yard");
    let name = key(CLIENT, stage);
    let of = |file: &str, value: Value| fs::write(home.join(file), value.to_string()).unwrap();
    of("last-read.json", json!({ log: { &name: 1, "s1": 1 } }));
    of("sessions.json", json!({ &name: "2026-01-01T00:00:00Z" }));
    let written = json!({ root(&yard): {"main": {"at": "2026-01-01T00:00:00Z", "order": 1}} });
    of("session-trees.json", json!({ &name: written }));
    name_server(&yard, 7500);
    let _server = lock::lock(&home.join("server.lock")).unwrap();
    let before = kept(&yard);
    for args in commands(&submission) {
        assert_refused(&args, &command(&yard, &args, WINDOW, stage));
        assert_eq!(kept(&yard), before, "{args:?}: Yard's state changed");
    }
    for session in [log, submission.as_str(), "s1"] {
        for args in [&["read", "--mark-read"][..], &["write"]] {
            assert_refused(args, &command(&yard, args, WINDOW, session));
            assert_eq!(kept(&yard), before, "{session}: Yard's state changed");
        }
    }
}

#[test]
fn a_refusal_comes_before_a_page_server_is_started_and_before_the_input_is_read() {
    let (yard, submission) = asked();
    let home = yard.scratch.home().join(".yard");
    fs::remove_file(home.join("paused.json")).unwrap();
    let before = kept(&yard);
    let port = crate::common::served::free_port().to_string();
    for args in [
        vec!["serve", "--background", "--port", &port],
        vec!["serve", "--port", &port],
        vec!["write", "--input", "no-such-file"],
        vec!["answer", "--input", "no-such-file"],
        vec!["read", "--tree", "no-such-directory"],
        vec!["task", "not an id"],
        vec!["wait", "--submission", &submission, "--heartbeat"],
    ] {
        let whole = [&args[..], &["--host", WINDOW, "--session", "s2"]].concat();
        assert_refused(&args, &yard.run(&whole));
        assert_eq!(kept(&yard), before, "{args:?}");
    }
    assert!(!lock::is_held(&home.join("server.lock")).unwrap());
}

#[test]
fn a_person_at_a_terminal_reads_the_refusal_on_standard_error() {
    let yard = open();
    let args = ["yard", "read", "--host", WINDOW, "--session", "s2"];
    let output = yard.scratch.loft_with(&args, Some(&yard.git), &yard.clock);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert!(stderr(&output).contains("no recorded start"));
}

/// What a conversation sends whose start its client never sent: a prompt, a call that ran, one that
/// failed, a commit and the turn's end.
pub(super) fn without_a_start(yard: &Yard, session: &str) -> Vec<Value> {
    let reads = Tool::Reads(CODE);
    vec![
        CLIENT.prompt(yard, session, "turn-one"),
        CLIENT.begins(yard, session, "one", reads),
        CLIENT.ends(yard, session, "one", reads, false),
        CLIENT.begins(yard, session, "two", reads),
        CLIENT.ends(yard, session, "two", reads, true),
        CLIENT.begins(yard, session, "three", Tool::Runs(COMMIT)),
        CLIENT.stop(yard, session, "turn-one"),
    ]
}

#[test]
fn a_prompt_tool_calls_and_a_stop_with_no_start_make_no_caller_and_no_activity() {
    let yard = open();
    let stage = yard.read("s1", &[])["stages"][0]["key"].clone();
    let stage = stage.as_str().unwrap();
    let before = kept(&yard);
    for hook in without_a_start(&yard, "s2") {
        let answer = reply(&yard, &hook);
        for refusal in ["deny", "additional_context", "Yard caller"] {
            assert!(!answer.to_string().contains(refusal), "{hook}: {answer}");
        }
        assert_eq!(kept(&yard), before, "{hook}");
        for session in ["s2", stage] {
            assert!(!taken(&yard, session), "{hook}: {session}");
        }
        assert_eq!(kept(&yard), before, "{hook}: a refused read");
    }
    // The start alone makes the conversation a caller, and only by its own id.
    context(&yard, &window(&yard, "s2"));
    assert!(taken(&yard, "s2"));
    assert!(!taken(&yard, stage) && !taken(&yard, "s3"));
}

#[test]
fn an_id_no_session_can_have_selects_no_file_though_its_path_holds_a_recorded_start() {
    let yard = open();
    context(&yard, &window(&yard, "s2"));
    let recorded = state_path(&yard, WINDOW, "s2");
    let sessions = recorded.parent().unwrap().parent().unwrap();
    let long = "s".repeat(129);
    let absolute = recorded.parent().unwrap().display().to_string();
    for id in [
        "",
        ".",
        "..",
        "./s2",
        "s2/",
        "s2/.",
        "../grok-build/s2",
        ".hidden",
        "a b",
        "a~b",
        &long,
        &absolute,
    ] {
        // Where a path made of it would lead.
        let dir = sessions.join(id);
        if fs::create_dir_all(&dir).is_ok() {
            let state = dir.join("state.json");
            if !state.exists() {
                fs::copy(&recorded, state).unwrap();
            }
        }
        let before = kept(&yard);
        assert!(!taken(&yard, id), "{id:?}");
        assert_eq!(kept(&yard), before, "{id:?}");
    }
    assert!(taken(&yard, "s2"));
}

#[test]
fn a_state_that_is_absent_cannot_be_read_or_names_no_directory_makes_no_caller() {
    let yard = open();
    context(&yard, &window(&yard, "s2"));
    let state = state_path(&yard, WINDOW, "s2");
    let whole = fs::read(&state).unwrap();
    for broken in [
        "",
        "{broken",
        "[3]",
        "{}",
        r#"{"dir": null}"#,
        r#"{"dir": 3}"#,
    ] {
        fs::write(&state, broken).unwrap();
        assert!(!taken(&yard, "s2"), "{broken}");
        assert_eq!(fs::read_to_string(&state).unwrap(), broken);
    }
    fs::remove_file(&state).unwrap();
    assert!(!taken(&yard, "s2"), "absent");
    fs::create_dir(&state).unwrap();
    assert!(!taken(&yard, "s2"), "a directory");
    fs::remove_dir(&state).unwrap();
    fs::write(&state, whole).unwrap();
    assert!(taken(&yard, "s2"), "whole again");
    // A start repairs what no longer reads.
    fs::write(&state, "{broken").unwrap();
    context(&yard, &window(&yard, "s2"));
    assert!(taken(&yard, "s2"), "a new start");
}

#[test]
fn a_start_is_recorded_in_the_selected_yard_home_alone() {
    let yard = open();
    context(&yard, &window(&yard, "s2"));
    let other = Scratch::empty();
    let other = other.0.canonicalize().unwrap().display().to_string();
    let args = ["read", "--host", WINDOW, "--session", "s2"];
    let output = yard.run_under(&args, &[("LOFT_YARD_HOME", &other)]);
    assert_refused(&args, &output);
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
    let own = yard.scratch.home().join(".yard").display().to_string();
    let output = yard.run_under(&args, &[("LOFT_YARD_HOME", &own)]);
    assert!(output.status.success(), "{}", stderr(&output));
}

/// A caller of the Agents Window, `s2`, with the working stage `own` and the active task `step`.
pub(super) fn working() -> Yard {
    let yard = begun(CLIENT);
    works(&yard, CLIENT, &[]);
    yard
}

/// Gives the caller `s2` of `client` that stage and that task, with `extra` arguments.
pub(super) fn works(yard: &Yard, client: Client, extra: &[&str]) {
    let batch = json!([
        {"id": "own", "kind": "stage", "title": "Own", "status": "active"},
        {"id": "step", "kind": "task", "stage": "own", "title": "Step", "state": "active",
         "assignee": {"host": client.host(), "session": "s2"}},
    ]);
    let extra = [&["--host", client.host()], extra].concat();
    let written = yard.write("s2", &batch.to_string(), &extra);
    assert_eq!(written["outcome"], "written", "{written}");
}

#[test]
fn a_started_caller_s_commands_run_in_its_own_tree_and_in_another_worktree() {
    let yard = working();
    let there = Scratch::with_reading_list();
    let tree = there.0.canonicalize().unwrap().display().to_string();
    let stage = json!([{"id": "there", "kind": "stage", "title": "There", "status": "active"}]);
    let own = ["--host", WINDOW, "--tree", &tree];
    let written = yard.write("s2", &stage.to_string(), &own);
    assert_eq!(written["outcome"], "written", "{written}");
    assert_eq!(written["tree"], json!(tree));
    let read = yard.read("s2", &[&own[..], &["--mark-read"]].concat());
    let by = &block(&read, "there")["version"]["act"]["by"];
    assert_eq!(by, &json!({"host": WINDOW, "session": "s2"}));
    // So does a run in that worktree, which the conversation did not start in.
    let args = ["yard", "read", "--host", WINDOW, "--session", "s2"];
    let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
    let output = command.args(args).current_dir(&tree).output().unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    for args in [
        &["protocol"][..],
        &["task", "step", "--state", "done", "--tree", "."],
        &["close", "--tree", &tree],
    ] {
        let output = self::command(&yard, args, WINDOW, "s2");
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
        document(args[0], &output);
    }
}

#[test]
fn other_hosts_and_commands_that_name_no_caller_need_no_recorded_start() {
    let (yard, submission) = asked();
    for host in ["claude-code", "codex", TERMINAL, "other-agent"] {
        for args in [
            &["read", "--mark-read"][..],
            &["write"],
            &["task", "step", "--state", "done"],
            &["continue", "--from", "s0"],
            &["protocol"],
        ] {
            let output = command(&yard, args, host, "s9");
            assert!(output.status.success(), "{host} {args:?}: {output:?}");
        }
        // Another's submission is refused by the rule it always was.
        let args = ["wait", "--timeout", "0", "--submission", &submission];
        let waited = document("wait", &command(&yard, &args, host, "s9"));
        assert!(!waited.to_string().contains("recorded start"), "{waited}");
    }
    for args in [
        &["read", "--host", WINDOW][..],
        &["protocol", "--host", WINDOW],
        &["page"],
        &["consultation"],
        &["doctor"],
    ] {
        let output = yard.run(args);
        assert!(!stderr(&output).contains("recorded start"), "{args:?}");
        assert_ne!(output.status.code(), Some(2), "{args:?}");
    }
    // A run that no hook saw names its session as whose it was, not as a caller.
    let usage = json!({"host": WINDOW, "session": "s2", "task": "step", "requests": [
        {"eventId": "one", "model": "m", "at": "2026-01-01T00:00:00Z", "tokens": {"input": 1}}]});
    let counted = document("usage", &yard.run_with(&["usage"], &usage.to_string()));
    assert_eq!(counted["errors"][0]["kind"], "task", "{counted}");
    // The same id in the other client is a caller of that client alone.
    reply(&yard, &Client::Terminal.start(&yard, "s2"));
    assert!(!taken(&yard, "s2"));
    assert!(state_path(&yard, TERMINAL, "s2").exists());
}

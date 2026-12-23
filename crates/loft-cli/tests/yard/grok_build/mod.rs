//! `loft yard hook --provider grok-build` through the shipped binary, on the native hook objects
//! of Grok Build's two local clients: a session's start and end, its turns and its tool calls, as
//! the Agents Window and the Terminal UI each send them, aliases included.

pub mod activity;
pub mod answers;
pub mod callers;
#[cfg(target_os = "macos")]
mod contract;
pub mod delivery;
pub mod guards;
#[cfg(unix)]
mod guide;
pub mod native;
pub mod privacy;
#[cfg(unix)]
mod skill;
mod startup;
mod tools;
mod wire;
mod workspace;

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::net::TcpListener;
use std::path::PathBuf;
#[cfg(unix)]
use std::process::Command;
use std::process::{Child, Output, Stdio};

use loft_ports::lock;
use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::events::dir as root;
use crate::common::yard::{ASK, BRANCH, Yard, document, name_server};
use crate::common::{Scratch, stderr, stdout};

/// The arguments that run the hook.
const HOOK: [&str; 3] = ["hook", "--provider", "grok-build"];

/// The Yard hosts of the Agents Window and of the Terminal UI.
pub const WINDOW: &str = "grok-build";
pub const TERMINAL: &str = "grok-build-tui";

/// The versions of the Terminal UI and of the Agents Window the contracts were last read against.
#[cfg(unix)]
const TERMINAL_VERSION: &str = "2.0.25";
#[cfg(unix)]
const WINDOW_VERSION: &str = "3.35.11";

/// What no reply, diagnostic or record may hold.
pub const SECRET: &str = "SECRET";

/// The callers whose reads of the one Yard Log are recorded, each with its revision.
pub fn readers(yard: &Yard) -> Value {
    let read = yard.home_file("last-read.json");
    let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
    assert_eq!(logs.len(), 1, "{read}");
    logs[0].clone()
}

/// The Agents Window's object for a new conversation in the scratch tree.
pub fn window(yard: &Yard, session: &str) -> Value {
    json!({
        "hook_event_name": "sessionStart",
        "conversation_id": session,
        "session_id": session,
        "workspace_roots": [root(yard)],
        "is_background_agent": false,
    })
}

/// The Terminal UI's object for a new session in the scratch tree, with both aliases it sends, as
/// the contract with the real client finds it.
pub fn terminal(yard: &Yard, session: &str) -> Value {
    json!({
        "hookEventName": "session_start",
        "sessionId": session,
        "cwd": root(yard),
        "workspaceRoot": root(yard),
        "timestamp": "2026-01-01T00:00:00.000000+00:00",
        "permissionMode": "default",
        "source": "new",
        "hook_event_name": "SessionStart",
        "session_id": session,
        "permission_mode": "default",
    })
}

/// `hook` with each of `fields` set, or removed where it is given none.
pub fn with(mut hook: Value, fields: &[(&str, Option<Value>)]) -> Value {
    let object = hook.as_object_mut().unwrap();
    for (name, value) in fields {
        match value {
            Some(value) => drop(object.insert((*name).to_owned(), value.clone())),
            None => drop(object.remove(*name)),
        }
    }
    hook
}

fn run(yard: &Yard, hook: &Value) -> Output {
    yard.run_with(&HOOK, &hook.to_string())
}

/// Runs the hook on `input`, given on standard input, with `extra` arguments.
fn piped(yard: &Yard, input: &[u8], extra: &[&str]) -> Output {
    let mut child = yard
        .scratch
        .command(Some(&yard.git), &yard.clock)
        .arg("yard")
        .args(HOOK)
        .args(extra)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

/// A client's shell that runs `line`, whose `GROK_SESSION_ID` is `session`, or is unset, with the
/// program `loft` for its `loft`.
#[cfg(unix)]
fn agent_shell(yard: &Yard, loft: &str, line: &str, session: Option<&str>) -> Command {
    let mut command = yard.agent_shell(loft, line);
    command.env_remove("GROK_SESSION_ID");
    if let Some(session) = session {
        command.env("GROK_SESSION_ID", session);
    }
    command
}

/// Runs `line` in an [`agent_shell`].
#[cfg(unix)]
fn shell(yard: &Yard, loft: &str, line: &str, session: Option<&str>) -> Output {
    agent_shell(yard, loft, line, session).output().unwrap()
}

/// The native reply to `hook`, from its document, held to its schema.
pub fn reply(yard: &Yard, hook: &Value) -> Value {
    let output = run(yard, hook);
    assert!(output.status.success(), "{hook}: {}", stderr(&output));
    document("hook", &output)["hookOutput"].clone()
}

/// The context the Agents Window's `hook` gives its agent.
pub fn context(yard: &Yard, hook: &Value) -> String {
    let reply = reply(yard, hook);
    let context = reply["additional_context"].as_str();
    context.unwrap_or_else(|| panic!("{reply}")).to_owned()
}

/// The branch's Yard Log, open by the stage of session `s1`, in a repository whose person stopped
/// the page server: a session start would otherwise start one that outlives its test.
pub fn open() -> Yard {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    stopped(&yard);
    yard
}

/// A repository that uses Loft, in which `client`'s session `s2` has started, whose person stopped
/// the page server.
pub fn begun(client: native::Client) -> Yard {
    let yard = Yard::opted_in();
    stopped(&yard);
    reply(&yard, &client.start(&yard, "s2"));
    yard
}

/// A file of the specification, one of the code, and the commit of both that the guards refuse.
pub const SPEC: &str = "spec/shelf.yaml";
pub const CODE: &str = "src/lib.rs";
pub const COMMIT: &str = "git commit -m both";

/// `yard` with a next commit that holds `spec/` and code, which a guard refuses.
pub fn refusing(mut yard: Yard) -> Yard {
    yard.git = yard.git.with("M ", SPEC).with("M ", CODE);
    yard
}

/// A repository at the guards' `level` whose next commit holds `spec/` and code, with the working
/// stage of `client`'s session `s2`, which has started, whose person stopped the page server.
fn staged(client: native::Client, level: &str) -> Yard {
    staged_in(begun(client), client.host(), level)
}

/// `yard` at the guards' `level` with a next commit that holds `spec/` and code, and the working stage
/// of session `s2` of `host`.
pub fn staged_in(yard: Yard, host: &str, level: &str) -> Yard {
    let mut yard = refusing(yard);
    yard.git = yard.git.with_config("loft.guards", level);
    let written = yard.write("s2", ASK, &["--host", host]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard
}

/// Names `yard` a page server that takes a connection and says nothing, for as long as what this gives
/// is held.
pub fn silent_server(yard: &Yard) -> (TcpListener, lock::Locked) {
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    name_server(yard, silent.local_addr().unwrap().port());
    let home = yard.scratch.home().join(".yard");
    let mut server = yard.home_file("server.json");
    server["instance"] = json!("an-instance");
    fs::write(home.join("server.json"), server.to_string()).unwrap();
    fs::write(home.join("token"), "a-token").unwrap();
    let held = lock::lock(&home.join("server.lock")).unwrap();
    (silent, held)
}

/// Runs the hook of any provider, which the arguments `command` run, on each of `hooks` at once, and
/// gives what each run printed, every one having succeeded.
pub fn together(command: &[&str], yard: &Yard, hooks: &[Value]) -> Vec<Output> {
    // Each command installs the git simulator again, which the page server reads as it takes an event:
    // every one is made ready before the first runs.
    let ready: Vec<_> = (hooks.iter().enumerate())
        .map(|(at, hook)| {
            let path = yard.scratch.home().join(format!("hook-{at}.json"));
            fs::write(&path, hook.to_string()).unwrap();
            let mut ready = yard.scratch.command(Some(&yard.git), &yard.clock);
            ready.arg("yard").args(command).arg("--input").arg(path);
            ready.stdout(Stdio::piped()).stderr(Stdio::piped());
            ready
        })
        .collect();
    let running: Vec<_> = (ready.into_iter())
        .map(|mut command| command.spawn().unwrap())
        .collect();
    let ended = running.into_iter().map(|child| {
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{}", stderr(&output));
        output
    });
    ended.collect()
}

/// Runs `hook` while another write holds Yard Log, whose lock it gives beside the running hook.
fn beside_a_write(yard: &Yard, hook: &Value) -> (lock::Locked, Child) {
    let (held, [running]) = together_beside_a_write(yard, BRANCH, [hook]);
    (held, running)
}

/// Runs `hooks` at once while another write holds the Yard Log of `branch`, whose lock it gives
/// beside the running hooks.
pub fn together_beside_a_write<const N: usize>(
    yard: &Yard,
    branch: &str,
    hooks: [&Value; N],
) -> (lock::Locked, [Child; N]) {
    together_beside_a_write_by(&HOOK, yard, branch, hooks)
}

/// [`together_beside_a_write`] for any provider, whose hook the arguments `command` run.
pub fn together_beside_a_write_by<const N: usize>(
    command: &[&str],
    yard: &Yard,
    branch: &str,
    hooks: [&Value; N],
) -> (lock::Locked, [Child; N]) {
    let locks = yard.scratch.0.join(".git/yard");
    let log = locks.join(format!("{}.lock", branch.replace('/', "%2F")));
    assert!(log.exists(), "{:?}", snapshot(&locks).keys());
    let held = lock::lock(&log).unwrap();
    let mut number = 0;
    let running = hooks.map(|hook| {
        number += 1;
        let path = yard.scratch.home().join(format!("hook-{number}.json"));
        fs::write(&path, hook.to_string()).unwrap();
        yard.spawn(&[command, &["--input", path.to_str().unwrap()]].concat())
    });
    (held, running)
}

pub fn stopped(yard: &Yard) {
    let output = yard.run(&["stop"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

/// Starts the page server of `yard` again, which its person had [`stopped`].
pub fn serves(yard: &Yard) -> Served {
    fs::remove_file(yard.scratch.home().join(".yard/paused.json")).unwrap();
    Served::start(yard, &[])
}

/// What the adapter keeps of `session` of `host`; null where it keeps nothing.
pub fn state(yard: &Yard, host: &str, session: &str) -> Value {
    state_in(&yard.scratch, host, session)
}

fn state_in(scratch: &Scratch, host: &str, session: &str) -> Value {
    fs::read(state_path_in(scratch, host, session))
        .map_or(Value::Null, |bytes| serde_json::from_slice(&bytes).unwrap())
}

pub fn state_path(yard: &Yard, host: &str, session: &str) -> PathBuf {
    state_path_in(&yard.scratch, host, session)
}

fn state_path_in(scratch: &Scratch, host: &str, session: &str) -> PathBuf {
    let home = scratch.home().join(".yard");
    home.join(host).join(session).join("state.json")
}

/// The events of `session` of `host` that wait for a page server.
pub fn queued(yard: &Yard, host: &str, session: &str) -> Vec<Value> {
    queued_in(&yard.scratch, host, session)
}

/// The model requests, or groups of them, among `events`.
pub fn requests(events: &[Value]) -> Vec<&Value> {
    let requests = events.iter().filter(|event| event["kind"] == "request");
    requests.collect()
}

/// [`queued`], in a repository that is no [`Yard`].
pub fn queued_in(scratch: &Scratch, host: &str, session: &str) -> Vec<Value> {
    let state = state_in(scratch, host, session);
    let of = |field: &str| state[field].as_array().cloned().unwrap_or_default();
    [of("in_flight"), of("events")].concat()
}

/// The kind of each of `events`, with the call it names, where it names one.
pub fn told(events: &[Value]) -> Vec<String> {
    let told = events.iter().map(|event| {
        let kind = event["kind"].as_str().unwrap();
        let call = event["call"].as_str();
        call.map_or_else(|| kind.to_owned(), |call| format!("{kind} {call}"))
    });
    told.collect()
}

/// The kind of each event of `client`'s session `s2` that waits, with the turn it is of; `-` where
/// it names none.
fn turns(yard: &Yard, client: native::Client) -> Vec<String> {
    let events = queued(yard, client.host(), "s2");
    let turns = events.iter().map(|event| {
        let kind = event["kind"].as_str().unwrap();
        format!("{kind} {}", event["turn"].as_str().unwrap_or("-"))
    });
    turns.collect()
}

/// Everything Yard keeps: the machine's files and the tree.
pub fn kept(yard: &Yard) -> [BTreeMap<String, Vec<u8>>; 2] {
    let machine = yard.scratch.home().join(".yard");
    let machine = if machine.exists() {
        snapshot(&machine)
    } else {
        BTreeMap::new()
    };
    [machine, snapshot(&yard.scratch.0)]
}

/// Asserts that nothing Yard keeps holds any of the `private` words.
pub fn keeps_none_of(yard: &Yard, private: &[&str]) {
    holds_none_of(kept(yard).into_iter().flatten(), private);
}

/// Asserts that none of `files`, each by its path, holds any of the `private` words.
pub fn holds_none_of(files: impl Iterator<Item = (String, Vec<u8>)>, private: &[&str]) {
    for (path, held) in files {
        let held = String::from_utf8_lossy(&held);
        for private in private {
            assert!(!held.contains(private), "{path}: {held}");
        }
    }
}

/// Runs `check` on a repository with Yard Log open and a page server named, where a read of Yard
/// Log would add the tree to those served, a marked one would record its revision, a session that
/// joins would be heard and a tool call would be kept, and asserts that nothing of these came to be.
fn untouched(check: impl FnOnce(&Yard)) {
    // The same repository does show a read.
    untouched_until(check, |yard| {
        reply(yard, &window(yard, "control"));
        let trees = yard.home_file("trees.json").to_string();
        assert!(trees.contains(&root(yard)), "{trees}");
        WINDOW
    });
}

/// [`untouched`] for any provider, whose own start of the session `control`, given by its host, is
/// then heard and read.
pub fn untouched_until(check: impl FnOnce(&Yard), control: impl FnOnce(&Yard) -> &'static str) {
    let yard = open();
    name_server(&yard, 7500);
    let server = yard.scratch.home().join(".yard/server.lock");
    let held = lock::lock(&server).unwrap();
    let before = kept(&yard);
    check(&yard);
    assert_eq!(kept(&yard), before, "Yard's state changed");
    let key = format!("{}~control", control(&yard));
    for file in ["last-read.json", "sessions.json"] {
        let shown = yard.home_file(file).to_string();
        assert!(shown.contains(&key), "{file}: {shown}");
    }
    drop(held);
}

/// Asserts that `hook` is refused with an error document and nothing of what it held.
pub fn refused(yard: &Yard, hook: &Value) {
    assert_refused(&run(yard, hook), &hook.to_string());
}

/// Asserts that `output` is the refusal of `what`, an error document with nothing of what it held.
pub fn assert_refused(output: &Output, what: &str) {
    assert_eq!(output.status.code(), Some(1), "{what}: {}", stdout(output));
    let document = document("hook", output);
    assert_eq!(document["outcome"], "error", "{what}");
    assert!(document.get("hookOutput").is_none(), "{what}");
    assert_eq!(document["errors"].as_array().unwrap().len(), 1, "{what}");
    for said in [stdout(output), stderr(output)] {
        assert!(!said.contains(SECRET), "{what}: {said}");
    }
}

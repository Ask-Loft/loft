//! The launcher of the GitHub Copilot plugin's hooks, `run-loft.sh`: it runs the `loft` on the search
//! path, else the one in cargo's bin, and hands on what that gives. Copilot blocks every tool call whose
//! hook fails, in projects that don't use Loft too, so where no `loft` serves the provider the launcher
//! leaves the call to Copilot and says so once, as the session starts.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

use super::github_copilot::EVENTS;
use crate::common::snapshot::copy_tree;
use crate::common::yard::github_copilot::{HOOK, HOOKS, NOTICE, PLUGIN, registered, stand_in};
use crate::common::{Scratch, isolate, stderr, stdout, workspace};

/// A client's session, whose plugin lies in a folder a shell would split and whose search path holds
/// the system's own programs alone.
struct Client {
    scratch: Scratch,
    path: String,
    cargo_home: Option<String>,
}

impl Client {
    fn new() -> Self {
        let client = Self {
            scratch: Scratch::empty(),
            path: "/usr/bin:/bin".to_owned(),
            cargo_home: None,
        };
        copy_tree(
            &workspace().join(PLUGIN).join(HOOKS),
            &client.root().join(HOOKS),
        );
        client
    }

    fn root(&self) -> PathBuf {
        self.scratch.home().join("a person's $plugins")
    }

    /// Puts a `loft` that runs `script` into `dir` of the person's home, and returns that folder.
    fn place(&self, dir: &str, script: &str) -> PathBuf {
        let dir = self.scratch.home().join(dir);
        stand_in(&dir.join("loft"), script);
        dir
    }

    /// The client with a `loft` that runs `script` first on its search path, in a folder a shell would
    /// split too.
    fn with(script: &str) -> Self {
        let mut client = Self::new();
        let dir = client.place("own bin", script);
        client.path = format!("{}:{}", dir.display(), client.path);
        client
    }

    /// Runs the hook the plugin registers for `event`, with `input` on standard input, as Copilot does.
    fn hook(&self, event: &str, input: &str) -> Output {
        let mut shell = Command::new("sh");
        isolate(&mut shell, &self.scratch.home());
        shell
            .args(["-c", &registered(event)])
            .current_dir(&self.scratch.0)
            .env("COPILOT_PLUGIN_ROOT", self.root())
            .env("PATH", &self.path)
            .env_remove("CARGO_HOME")
            .envs(self.cargo_home.iter().map(|home| ("CARGO_HOME", home)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut running = shell.spawn().unwrap();
        // A hook that leaves its input unread breaks the client's pipe, which fails here.
        let mut given = running.stdin.take().unwrap();
        given.write_all(input.as_bytes()).unwrap();
        drop(given);
        running.wait_with_output().unwrap()
    }

    /// Whether the start's hook ran a `loft` made by [`says`], by the word that one says.
    fn ran(&self) -> String {
        let output = self.hook("SessionStart", "{}");
        assert!(output.status.success(), "{}", stderr(&output));
        stdout(&output)
    }

    /// Asserts that the start gives the notice and that every other hook leaves the call to Copilot.
    fn assert_unavailable(&self) {
        // More than a pipe holds, so that an unread one is noticed.
        let input = json!({ "tool_input": "x".repeat(1 << 20) }).to_string();
        for event in EVENTS {
            let output = self.hook(event, &input);
            assert!(output.status.success(), "{event}: {}", stderr(&output));
            if event == "SessionStart" {
                let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
                assert_eq!(reply, json!({ "additionalContext": NOTICE }));
            } else {
                assert_eq!(stdout(&output), "", "{event}");
            }
        }
    }
}

/// A `loft` that says `word`.
fn says(word: &str) -> String {
    format!("cat > /dev/null; printf {word}")
}

#[test]
fn the_launcher_runs_the_provider_s_hook_on_the_object_copilot_gave_and_hands_on_its_reply() {
    let client = Client::with(r#"printf '%s\n' "loft $*"; cat; printf 'told' >&2"#);
    for event in EVENTS {
        let input = json!({ "hook_event_name": event }).to_string();
        let output = client.hook(event, &input);
        assert!(output.status.success(), "{event}");
        assert_eq!(stdout(&output), format!("{HOOK}\n{input}"), "{event}");
        assert_eq!(stderr(&output), "told", "{event}");
    }
}

#[test]
fn with_no_loft_a_start_says_that_yard_is_unavailable_and_no_other_hook_decides_anything() {
    Client::new().assert_unavailable();
    // Neither a folder nor a file nobody may run is a `loft`.
    let mut client = Client::new();
    let bin = client.scratch.home().join("bin");
    fs::create_dir_all(bin.join("loft")).unwrap();
    fs::create_dir_all(client.scratch.home().join(".cargo/bin")).unwrap();
    fs::write(client.scratch.home().join(".cargo/bin/loft"), "").unwrap();
    client.path = format!("{}:{}", bin.display(), client.path);
    client.assert_unavailable();
}

#[test]
fn a_loft_that_rejects_the_provider_as_a_usage_error_is_as_good_as_none() {
    // It leaves its input unread, as one that stops at its arguments does.
    Client::with("echo 'invalid value' >&2; exit 2").assert_unavailable();
    // That is the code `loft` itself gives for a provider it doesn't know.
    let loft = Scratch::empty().loft(&["yard", "hook", "--provider", "another-client"]);
    assert_eq!(loft.status.code(), Some(2), "{}", stderr(&loft));
}

#[test]
fn a_refusal_and_every_failure_of_an_available_loft_reach_copilot_as_they_are() {
    let refusal = json!({"permissionDecision": "deny", "permissionDecisionReason": "It's no"});
    let refusal = refusal.to_string();
    let client = Client::with(&format!("cat > /dev/null; cat <<'END'\n{refusal}\nEND"));
    let output = client.hook("PreToolUse", "{}");
    assert!(output.status.success());
    assert_eq!(stdout(&output), format!("{refusal}\n"));
    // An error, a crash, a program its own interpreter can't start, and one that was killed.
    for (script, code) in [
        ("echo why >&2; exit 1", 1),
        ("echo why >&2; exit 101", 101),
        ("echo why >&2; exit 127", 127),
        ("echo why >&2; kill -9 $$", 137),
    ] {
        let client = Client::with(script);
        for event in ["SessionStart", "PreToolUse"] {
            let output = client.hook(event, "{}");
            assert_eq!(output.status.code(), Some(code), "{event}: {script}");
            assert_eq!(stdout(&output), "", "{event}: {script}");
            assert!(stderr(&output).starts_with("why\n"), "{event}: {script}");
        }
    }
    // The provider's own: a hook that names no session fails with 1, never as a usage error.
    let client = Client::with(concat!("exec '", env!("CARGO_BIN_EXE_loft"), "' \"$@\""));
    for input in ["", "no JSON", "[]", r#"{"hook_event_name": "PreToolUse"}"#] {
        let output = client.hook("PreToolUse", input);
        assert_eq!(output.status.code(), Some(1), "{input}");
        assert_ne!(stderr(&output), "", "{input}");
    }
}

#[test]
fn the_launcher_prefers_the_search_path_and_then_looks_in_the_bin_of_cargo_s_home() {
    let mut client = Client::with(&says("path"));
    client.place(".cargo/bin", &says("cargo"));
    let elsewhere = client.place("elsewhere/bin", &says("elsewhere"));
    assert_eq!(client.ran(), "path");
    client.path = "/usr/bin:/bin".to_owned();
    assert_eq!(client.ran(), "cargo");
    let home = elsewhere.parent().unwrap().display().to_string();
    client.cargo_home = Some(home);
    assert_eq!(client.ran(), "elsewhere");
}

#[test]
fn the_launcher_runs_nothing_that_a_relative_search_path_would_take_from_the_project() {
    let mut client = Client::new();
    for file in [
        "loft",
        "bin/loft",
        ".cargo/bin/loft",
        "node_modules/.bin/loft",
    ] {
        stand_in(&client.scratch.0.join(file), &says("project"));
    }
    client.path = format!(".::bin:{}:", client.path);
    client.cargo_home = Some(".cargo".to_owned());
    client.assert_unavailable();
    // One further along is still found.
    let bin = client.place("bin", &says("person"));
    client.path = format!("{}:{}", client.path, bin.display());
    assert_eq!(client.ran(), "person");
}

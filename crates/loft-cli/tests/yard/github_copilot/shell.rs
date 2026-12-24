//! For whom the commands of `loft yard` act in a Copilot agent's shell, where the runtime names the
//! session in `COPILOT_AGENT_SESSION_ID`: a `github-copilot` caller that is another session is refused
//! before any command reads or changes a thing, and nothing else is.

use std::fs;

use loft_ports::lock;
use serde_json::json;

use super::{HOST, SHELL_SESSION, context, start};
use crate::common::served::free_port;
use crate::common::stderr;
use crate::common::yard::{document, name_server};
use crate::yard::grok_build::callers::recorded::{
    asked, assert_refused_with, command_under, commands,
};
use crate::yard::grok_build::delivery::Started;
use crate::yard::grok_build::kept;

/// What each refusal says, whichever id it refuses.
const WORDS: [&str; 2] = [
    "the caller is not the session of this Copilot shell",
    "Do not try another ID",
];

#[test]
fn a_shell_s_own_session_is_taken_with_no_start_before_it() {
    let (yard, _) = asked();
    let shell = [(SHELL_SESSION, "s2")];
    for args in [
        &["protocol"][..],
        &["read", "--mark-read", "--context"],
        &["write"],
        &["task", "step", "--state", "done"],
        &[
            "task",
            "--release",
            "--agent",
            "w1",
            "--agent-type",
            "worker",
        ],
    ] {
        let output = command_under(&yard, args, (HOST, "s2"), &shell);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    }
    let read = yard.home_file("last-read.json").to_string();
    assert!(read.contains("github-copilot~s2"), "{read}");
}

#[test]
fn every_command_refuses_a_caller_that_is_not_the_shell_s_session_before_it_acts() {
    let (yard, submission) = asked();
    // The session named is active: it started, read Yard Log and is served.
    context(&yard, &start(&yard, "s2"));
    name_server(&yard, 7500);
    let home = yard.scratch.home().join(".yard");
    let _server = lock::lock(&home.join("server.lock")).unwrap();
    let before = kept(&yard);
    for args in commands(&submission) {
        let output = command_under(&yard, &args, (HOST, "s2"), &[(SHELL_SESSION, "s3")]);
        assert_refused_with(&args, &output, &WORDS);
        for id in ["s2", "s3"] {
            assert!(!stderr(&output).contains(id), "{args:?}: {output:?}");
        }
        assert_eq!(kept(&yard), before, "{args:?}: Yard's state changed");
    }
}

#[test]
fn a_shell_session_that_is_no_exact_id_is_no_caller_s_own() {
    let (yard, _) = asked();
    let before = kept(&yard);
    for (session, own) in [
        ("s2", ""),
        ("s2", " s2"),
        ("s2", "s2 "),
        ("s2", "S2"),
        ("s2", "s22"),
        // An id no session can have is none, though the caller gives the same.
        ("../outside", "../outside"),
        ("", ""),
    ] {
        for args in [&["read", "--mark-read"][..], &["write"]] {
            let output = command_under(&yard, args, (HOST, session), &[(SHELL_SESSION, own)]);
            assert_refused_with(args, &output, &WORDS);
            assert_eq!(kept(&yard), before, "{own:?}: Yard's state changed");
        }
    }
}

#[cfg(unix)]
#[test]
fn a_shell_session_that_is_no_text_is_no_caller_s_own() {
    use std::os::unix::ffi::OsStrExt as _;
    let (yard, _) = asked();
    let before = kept(&yard);
    let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
    command.env(SHELL_SESSION, std::ffi::OsStr::from_bytes(b"s2\xff"));
    let args = ["read", "--mark-read"];
    command.arg("yard").args(args).args(["--host", HOST]);
    let output = command
        .args(["--session", "s2", "--format", "json"])
        .output()
        .unwrap();
    assert_refused_with(&args, &output, &WORDS);
    assert_eq!(kept(&yard), before);
}

#[test]
fn a_refusal_comes_before_a_page_server_is_started_and_before_the_input_is_read() {
    let (yard, submission) = asked();
    let yard = Started(yard);
    let yard = &yard.0;
    let home = yard.scratch.home().join(".yard");
    fs::remove_file(home.join("paused.json")).unwrap();
    let before = kept(yard);
    let port = free_port().to_string();
    for args in [
        vec!["serve", "--background", "--port", &port],
        vec!["write", "--input", "no-such-file"],
        vec!["read", "--tree", "no-such-directory"],
        vec!["wait", "--submission", &submission, "--heartbeat"],
    ] {
        let whole = [&args[..], &["--host", HOST, "--session", "s2"]].concat();
        let output = yard.run_under(&whole, &[(SHELL_SESSION, "s3")]);
        assert_refused_with(&args, &output, &WORDS);
        assert_eq!(kept(yard), before, "{args:?}");
    }
    assert!(!lock::is_held(&home.join("server.lock")).unwrap());
}

#[test]
fn other_hosts_commands_that_name_no_caller_and_every_other_shell_are_left_as_they_were() {
    let (yard, _) = asked();
    let some = [
        &["read", "--mark-read"][..],
        &["write"],
        &["task", "step", "--state", "done"],
        &["continue", "--from", "s0"],
        &["protocol"],
    ];
    let in_shell = [(SHELL_SESSION, "s3")];
    for host in ["claude-code", "codex", "grok-build-tui", "other-agent"] {
        for args in some {
            for shell in [&in_shell[..], &[(SHELL_SESSION, "../outside")]] {
                let output = command_under(&yard, args, (host, "s9"), shell);
                assert!(output.status.success(), "{host} {args:?}: {output:?}");
            }
        }
    }
    // Outside a Copilot shell a caller of the provider's is taken as it is named.
    for args in some {
        let output = command_under(&yard, args, (HOST, "s9"), &[]);
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
    for args in [
        &["read", "--host", HOST][..],
        &["protocol", "--host", HOST],
        &["page"],
        &["consultation"],
    ] {
        let output = yard.run_under(args, &in_shell);
        assert!(!stderr(&output).contains("Copilot shell"), "{args:?}");
        assert_ne!(output.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn a_session_may_continue_another_only_as_the_shell_s_own() {
    let (yard, _) = asked();
    let args = ["continue", "--from", "s1"];
    let refused = command_under(&yard, &args, (HOST, "s2"), &[(SHELL_SESSION, "s1")]);
    assert_refused_with(&args, &refused, &WORDS);
    let taken = command_under(&yard, &args, (HOST, "s2"), &[(SHELL_SESSION, "s2")]);
    assert_eq!(document("continue", &taken)["outcome"], "recorded");
    let kept = yard.home_file("continuations.json");
    assert_eq!(kept, json!({"github-copilot~s2": "s1"}));
}

//! Yard Client where `loft.yard` is `request`: it waits in each session until the session asks for
//! it, as `loft yard protocol` reports and the Claude and Codex hooks answer.

mod asked;
mod claude;
mod codex;
mod grok_build;
mod served;

use std::fs;

use serde_json::{Value, json};

use crate::common::yard::claude::{context, hook, input};
use crate::common::yard::{ASK, Yard, document};
use crate::common::{stderr, stdout};
use crate::yard::grok_build::stopped;

/// `yard`, in a repository whose own configuration sets `loft.yard` to `request`.
pub fn on_request(mut yard: Yard) -> Yard {
    yard.git = yard.git.with_config("loft.yard", "request");
    yard
}

/// [`on_request`], whose person stopped the page server.
pub fn waiting(yard: Yard) -> Yard {
    let yard = on_request(yard);
    stopped(&yard);
    yard
}

/// The sessions kept as having asked.
pub fn asked(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/asked.json");
    fs::read(path).map_or(Value::Null, |held| serde_json::from_slice(&held).unwrap())
}

/// The words of a prompt that asks in a host with no command for it, with more of the prompt that
/// nothing may keep.
pub const ASKING: &str = "Use Yard\nSECRET plan";

/// Prompts that do not ask in such a host, however near they come.
pub const NOT_ASKING: [&str; 11] = [
    "",
    "Please Use Yard",
    "use yard",
    "Use Yard.",
    "Use Yard ",
    " Use Yard",
    "Use Yard for this",
    "\nUse Yard",
    "Plan the shelf.\nUse Yard",
    "/loft:yard",
    "$loft:yard",
];

/// `yard`, in a repository whose own configuration sets `loft.yard` to true, where Yard Client
/// does not wait.
pub fn always_on(mut yard: Yard) -> Yard {
    yard.git = yard.git.with_config("loft.yard", "true");
    yard
}

/// A Claude Code session start of `session`, of the source `startup`.
pub fn start(yard: &Yard, session: &str) -> Value {
    let mut start = input(yard, "SessionStart", session);
    start["source"] = json!("startup");
    start
}

/// The hook of `prompt`, which the person submits in the Claude Code session `session`.
pub fn submits(yard: &Yard, session: &str, prompt: &str) -> Value {
    let mut submits = input(yard, "UserPromptSubmit", session);
    submits["prompt"] = json!(prompt);
    submits
}

/// The `PreToolUse` hook of the load of `skill` by the main agent of the Claude Code session
/// `session`.
pub fn loads(yard: &Yard, session: &str, skill: &str) -> Value {
    let mut loads = input(yard, "PreToolUse", session);
    loads["tool_name"] = json!("Skill");
    loads["tool_input"] = json!({"skill": skill});
    loads
}

/// Makes the Claude Code session `session` ask for Yard with a prompt.
pub fn asks(yard: &Yard, session: &str) {
    let answered = hook(yard, &submits(yard, session, "/loft:yard"), None);
    assert!(context(&answered).is_some(), "{answered}");
}

/// Whether Yard Client waits in the Claude Code session `session` as it starts: it is told that,
/// and is given no briefing.
pub fn waits(yard: &Yard, session: &str) -> bool {
    let started = hook(yard, &start(yard, session), None);
    let told = context(&started).unwrap_or_else(|| panic!("no context in {started}"));
    told.starts_with("Yard Client waits in this repository")
}

/// What `loft yard protocol` reports of the working tree of `yard`, with `extra` arguments.
fn working_tree(yard: &Yard, extra: &[&str]) -> Value {
    let output = yard.run(&[&["protocol"], extra].concat());
    assert!(output.status.success(), "{}", stderr(&output));
    document("protocol", &output)["workingTree"].clone()
}

#[test]
fn loft_yard_set_to_request_makes_each_worktree_of_the_repository_wait_whatever_it_holds() {
    let empty = on_request(Yard::new());
    let specified = on_request(Yard::with_spec());
    let locked = on_request(Yard::new());
    fs::write(locked.scratch.0.join("loft.lock.json"), "{}\n").unwrap();
    let logged = on_request(Yard::new());
    logged.write("s0", ASK, &[]);
    for (yard, by) in [
        (&empty, "config"),
        (&specified, "spec"),
        (&locked, "lock"),
        (&logged, "yard-log"),
    ] {
        assert_eq!(
            working_tree(yard, &[]),
            json!({"usesLoft": true, "by": by, "onRequest": true})
        );
        assert!(waits(yard, "s1"), "{by}");
    }
}

#[test]
fn the_protocol_reports_that_yard_client_waits_only_for_a_session_that_has_not_asked() {
    let yard = on_request(Yard::new());
    asks(&yard, "s1");
    assert_eq!(
        working_tree(&yard, &["--session", "s1"]),
        json!({"usesLoft": true, "by": "config"})
    );
    for extra in [&[][..], &["--session", "s2"]] {
        assert_eq!(
            working_tree(&yard, extra),
            json!({"usesLoft": true, "by": "config", "onRequest": true}),
            "{extra:?}"
        );
    }
    assert_eq!(
        working_tree(&always_on(Yard::new()), &[]),
        json!({"usesLoft": true, "by": "config"})
    );
}

#[test]
fn without_json_the_report_says_that_yard_client_waits_and_names_what_asks_for_it() {
    let yard = on_request(Yard::new());
    let output = yard
        .scratch
        .loft_with(&["yard", "protocol"], Some(&yard.git), &yard.clock);
    let said = stdout(&output);
    assert!(
        said.contains(
            "Yard Client waits in it until a session asks, since `loft.yard` is `request`"
        ) && said.contains("`/loft:assembly` or `/loft:yard` in Claude Code")
            && said.contains("`$loft:yard` in Codex"),
        "{said}"
    );
}

#[test]
fn a_session_that_asked_is_served_with_no_git_asked() {
    let yard = on_request(Yard::with_spec());
    asks(&yard, "s1");
    let args = ["yard", "protocol", "--session", "s1", "--format", "json"];
    for git in [None, Some(&yard.git)] {
        let output = yard.scratch.loft_with(&args, git, &yard.clock);
        assert_eq!(
            document("protocol", &output)["workingTree"],
            json!({"usesLoft": true, "by": "spec"})
        );
    }
}

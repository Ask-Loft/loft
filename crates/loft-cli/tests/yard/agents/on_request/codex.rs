//! A Codex session in which Yard Client waits: what its hooks and its watch are answered, and
//! that a prompt that names the `yard` skill asks for Yard.

use std::fs;
use std::time::Duration;

use loft_ports::lock;
use serde_json::{Value, json};

use super::{always_on, on_request};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};
use crate::common::{stderr, within};
use crate::yard::agents::stay_out::codex_session;
use crate::yard::codex::{event, hook, watch};

/// The context a hook's document gives, where it gives one.
fn context(document: &Value) -> Option<&str> {
    document["hookOutput"]["hookSpecificOutput"]["additionalContext"].as_str()
}

/// The hook of `prompt`, which the person submits.
fn submits(yard: &Yard, prompt: &str) -> Value {
    let mut submits = event(yard, "UserPromptSubmit");
    submits["prompt"] = json!(prompt);
    submits
}

#[test]
fn a_waiting_codex_session_is_told_in_one_line_that_yard_client_waits_and_what_asks_for_it() {
    let yard = on_request(Yard::with_spec());
    let started = hook(&yard, &event(&yard, "SessionStart"));
    let told = context(&started).unwrap();
    assert!(
        told.chars().count() <= 400 && !told.contains('\n'),
        "{told}"
    );
    for said in [
        "waits in this repository until the person asks",
        "`$loft:yard`",
        "keep no Yard Log",
    ] {
        assert!(told.contains(said), "{said} in {told}");
    }
}

#[test]
fn every_other_hook_of_a_waiting_codex_session_is_answered_with_nothing_and_writes_nothing() {
    let yard = on_request(Yard::with_spec());
    let before = snapshot(&yard.scratch.0);
    for each in codex_session(&yard) {
        let answered = hook(&yard, &each);
        if each["hook_event_name"] == "SessionStart" {
            assert!(context(&answered).is_some(), "{each}");
        } else {
            assert_eq!(answered["hookOutput"], json!({}), "{each}");
        }
    }
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert!(!yard.scratch.0.join(".git").exists(), "git's directory");
    assert!(!yard.scratch.home().join(".yard").exists(), "~/.yard/");
}

#[test]
fn the_watch_of_a_waiting_codex_session_starts_no_worker_and_no_page_server() {
    let yard = on_request(Yard::new());
    for input in [event(&yard, "SessionStart"), submits(&yard, "Fix it.")] {
        let output = yard.run_with(&["codex", "watch"], &input.to_string());
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(document("codex-watch", &output)["hookOutput"], json!({}));
    }
    assert!(!yard.scratch.home().join(".yard").exists());
}

#[test]
fn a_prompt_that_names_the_yard_skill_is_given_the_context_a_codex_session_start_gives() {
    let yard = on_request(Yard::new());
    let asked = hook(&yard, &submits(&yard, "Plan the shelf with $loft:yard."));
    let on = always_on(Yard::new());
    let started = hook(&on, &event(&on, "SessionStart"));
    assert!(context(&asked).is_some(), "{asked}");
    assert_eq!(context(&asked), context(&started));
    let mut subagent = event(&yard, "SubagentStart");
    subagent["agent_id"] = json!("child");
    subagent["agent_type"] = json!("reviewer");
    assert!(context(&hook(&yard, &subagent)).is_some());
}

#[test]
fn a_prompt_that_names_another_skill_asks_for_nothing_in_codex() {
    let yard = on_request(Yard::new());
    for prompt in ["$loft:yard-page", "$loft:loft-spec", "yard", "$yard", ""] {
        let answered = hook(&yard, &submits(&yard, prompt));
        assert_eq!(answered["hookOutput"], json!({}), "{prompt}");
    }
    assert!(!yard.scratch.home().join(".yard").exists());
}

#[test]
fn the_watch_of_the_prompt_that_asks_starts_the_session_s_worker_before_or_after_its_hook() {
    for hook_first in [true, false] {
        let yard = on_request(Yard::new());
        let served = Served::start(&yard, &[]);
        let asking = submits(&yard, "$loft:yard");
        if hook_first {
            hook(&yard, &asking);
        }
        let port = served.port.to_string();
        let mut worker = watch(&yard, &asking, &yard.clock, &["--port", &port]);
        let session = yard.scratch.home().join(".yard/codex/codex-session");
        let held = session.join("worker.lock");
        assert!(
            within(Duration::from_secs(3), || held.exists()
                && lock::is_held(&held).unwrap()),
            "no worker, with the hook first: {hook_first}"
        );
        if !hook_first {
            hook(&yard, &asking);
        }
        hook(&yard, &event(&yard, "SessionEnd"));
        assert!(
            within(Duration::from_secs(3), || worker
                .0
                .try_wait()
                .unwrap()
                .is_some()),
            "the worker outlived its session"
        );
        let asked = fs::read_to_string(yard.scratch.home().join(".yard/asked.json")).unwrap();
        assert!(asked.contains("codex-session"), "{asked}");
    }
}

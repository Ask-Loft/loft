//! A Claude Code session in which Yard Client waits: what its hooks are answered, what asks for
//! Yard, and that nothing is written or heard before that.

use std::fs;

use serde_json::{Value, json};

use super::{always_on, asks, loads, on_request, start, submits, waits};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{context, denied, hook, input};
use crate::common::yard::events::log;
use crate::common::yard::{ASK, Yard};
use crate::yard::agents::stay_out::claude_session;

/// The `SubagentStart` hook of a subagent of `session`.
fn subagent(yard: &Yard, session: &str) -> Value {
    let mut subagent = input(yard, "SubagentStart", session);
    subagent["agent_id"] = json!("child");
    subagent["agent_type"] = json!("reviewer");
    subagent
}

#[test]
fn a_waiting_session_is_told_in_one_line_that_yard_client_waits_and_what_asks_for_it() {
    let yard = on_request(Yard::with_spec());
    let started = hook(&yard, &start(&yard, "s1"), None);
    let told = context(&started).unwrap();
    assert!(
        told.chars().count() <= 400 && !told.contains('\n'),
        "{told}"
    );
    for said in [
        "waits in this repository until the person asks",
        "`/loft:assembly`",
        "`/loft:yard`",
        "keep no Yard Log",
    ] {
        assert!(told.contains(said), "{said} in {told}");
    }
}

#[test]
fn every_other_hook_of_a_waiting_session_is_answered_with_nothing_and_writes_nothing() {
    let yard = on_request(Yard::with_spec());
    let before = snapshot(&yard.scratch.0);
    for each in claude_session(&yard) {
        let answered = hook(&yard, &each, Some("4242"));
        if each["hook_event_name"] == "SessionStart" {
            assert!(context(&answered).is_some(), "{each}");
        } else {
            assert_eq!(answered["hookOutput"], json!({}), "{each}");
        }
    }
    assert_eq!(
        hook(&yard, &subagent(&yard, "s1"), None)["hookOutput"],
        json!({})
    );
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    assert!(!yard.scratch.0.join(".git").exists(), "git's directory");
    assert!(!yard.scratch.home().join(".yard").exists(), "~/.yard/");
}

#[test]
fn a_running_page_server_hears_nothing_of_a_waiting_session() {
    let yard = on_request(Yard::new());
    yard.write("s1", ASK, &["--send"]);
    let _served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    for (event, mode) in [
        ("SessionStart", "default"),
        ("UserPromptSubmit", "plan"),
        ("Stop", "default"),
        ("PostCompact", "default"),
    ] {
        let mut each = input(&yard, event, "s9");
        each["permission_mode"] = json!(mode);
        each["source"] = json!("startup");
        hook(&yard, &each, None);
    }
    assert_eq!(log(&yard, "s9"), Vec::<Value>::new());
    let heard = yard.scratch.home().join(".yard/sessions.json");
    let heard = fs::read_to_string(heard).unwrap_or_default();
    assert!(!heard.contains("\"s9\""), "{heard}");
}

#[test]
fn a_prompt_that_opens_with_either_command_is_given_the_context_a_session_start_gives() {
    for (prompt, log) in [
        ("/loft:assembly", false),
        ("/loft:yard Plan the shelf", true),
    ] {
        let (waiting, on) = (on_request(Yard::new()), always_on(Yard::new()));
        if log {
            waiting.write("s0", ASK, &[]);
            on.write("s0", ASK, &[]);
        }
        let asked = hook(&waiting, &submits(&waiting, "s1", prompt), None);
        let started = hook(&on, &start(&on, "s1"), None);
        let given = |yard: &Yard, answered: &Value| {
            let top = yard.scratch.0.canonicalize().unwrap();
            let text = context(answered).unwrap_or_else(|| panic!("{answered}"));
            text.replace(&top.display().to_string(), "<top>")
        };
        assert_eq!(given(&waiting, &asked), given(&on, &started), "{prompt}");
        assert_eq!(
            asked["hookOutput"]["hookSpecificOutput"]["hookEventName"],
            "UserPromptSubmit"
        );
    }
}

#[test]
fn after_the_session_asked_each_later_hook_is_answered_as_where_yard_client_does_not_wait() {
    let asked = on_request(Yard::new());
    asks(&asked, "s1");
    let on = always_on(Yard::new());
    for later in [
        |yard: &Yard| subagent(yard, "s1"),
        |yard: &Yard| input(yard, "PostToolUse", "s1"),
        |yard: &Yard| loads(yard, "s1", "loft:yard"),
        |yard: &Yard| submits(yard, "s1", "/loft:yard"),
        |yard: &Yard| input(yard, "Stop", "s1"),
        |yard: &Yard| start(yard, "s1"),
    ] {
        let (after, always) = (later(&asked), later(&on));
        assert_eq!(
            hook(&asked, &after, None)["hookOutput"],
            hook(&on, &always, None)["hookOutput"],
            "{after}"
        );
    }
    assert!(context(&hook(&asked, &subagent(&asked, "s1"), None)).is_some());
}

#[test]
fn a_prompt_that_only_mentions_a_command_or_opens_with_a_longer_one_asks_for_nothing() {
    let yard = on_request(Yard::new());
    for prompt in [
        "What does /loft:yard do?",
        "/loft:yard-page",
        "/loft:assembly-line",
        "/loft:loft-spec",
        "Fix the shelf.",
        "",
    ] {
        let answered = hook(&yard, &submits(&yard, "s1", prompt), None);
        assert_eq!(answered["hookOutput"], json!({}), "{prompt}");
    }
    assert!(waits(&yard, "s1"));
    assert!(!yard.scratch.home().join(".yard").exists());
}

#[test]
fn the_load_of_the_assembly_skill_asks_for_yard_and_is_given_the_briefing_with_no_decision() {
    let yard = on_request(Yard::new());
    let loaded = hook(&yard, &loads(&yard, "s1", "loft:assembly"), None);
    assert!(
        context(&loaded).is_some_and(|text| text.contains("no Yard Log yet")),
        "{loaded}"
    );
    let output = &loaded["hookOutput"]["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert!(output.get("permissionDecision").is_none(), "{loaded}");
    assert!(!waits(&yard, "s1"));
}

#[test]
fn the_load_of_the_yard_skill_is_refused_naming_the_commands_that_ask_for_yard() {
    let yard = on_request(Yard::new());
    let refused = hook(&yard, &loads(&yard, "s1", "loft:yard"), None);
    let reason = denied(&refused).unwrap_or_else(|| panic!("{refused}"));
    assert!(
        reason.contains("waits in this repository until the person asks")
            && reason.contains("`/loft:yard`")
            && reason.contains("`/loft:assembly`"),
        "{reason}"
    );
    assert!(waits(&yard, "s1"));
}

#[test]
fn the_load_of_any_other_skill_is_answered_with_nothing_and_the_session_goes_on_waiting() {
    let yard = on_request(Yard::new());
    for skill in ["loft:loft-spec", "code-review", "yard", "other:assembly"] {
        let answered = hook(&yard, &loads(&yard, "s1", skill), None);
        assert_eq!(answered["hookOutput"], json!({}), "{skill}");
    }
    let mut other = loads(&yard, "s1", "loft:assembly");
    other["tool_name"] = json!("Read");
    assert_eq!(hook(&yard, &other, None)["hookOutput"], json!({}));
    assert!(waits(&yard, "s1"));
}

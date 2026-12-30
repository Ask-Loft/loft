//! The notices kept for a session about the other side of a split, as the Claude Yard hook gives
//! them: at a session start after the briefing, at a prompt and at a tool call's end of the
//! session's main agent, together and the oldest first, each once; at a hook of the session that
//! continues it; and never at a subagent's hook, which leaves them kept.

use std::fs;

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::common::yard::claude::{context, hook, input};

/// The line the context ends with, as the Loft mod gives it.
const FOOTER: &str = "Read Yard Log with `yard_read` before writing.";

/// The Assembly the notices tell of.
const KEY: &str = "01a2bd0c-6dd2-724e-ba7e-f25be1b83706";

/// Yard Log open on an active stage by session `s1`, and `texts` kept as notices for the session
/// `session`, the oldest first, in the Yard home.
fn kept(session: &str, texts: &[&str]) -> Yard {
    let yard = Yard::new();
    let stage = r#"[{"id":"build","kind":"stage","title":"Build","status":"active"}]"#;
    yard.write("s1", stage, &[]);
    let notices: Vec<Value> = (texts.iter())
        .map(|text| {
            json!({"at": "2026-12-28T10:00:00Z", "text": text,
                   "assembly": {"name": "Shelves", "key": KEY, "branch": "feat/shelves"}})
        })
        .collect();
    let home = yard.scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    let all = json!({ session: notices });
    fs::write(home.join("notices.json"), all.to_string()).unwrap();
    yard
}

/// A notice as the agent is given it, telling of [`KEY`] that `text`.
fn told(text: &str) -> String {
    format!("Yard notice of the Assembly \"Shelves\" ({KEY}), on `feat/shelves`: {text}")
}

/// The end of a tool call of session `session`'s main agent, or of the subagent `agent` where one
/// is named.
fn tool_end(yard: &Yard, session: &str, agent: Option<&str>) -> Value {
    let mut ended = input(yard, "PostToolUse", session);
    ended["tool_name"] = json!("Read");
    if let Some(agent) = agent {
        ended["agent_id"] = json!(agent);
        ended["agent_type"] = json!("reviewer");
    }
    ended
}

/// The notices the Yard home keeps, by session.
fn still_kept(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/notices.json");
    fs::read_to_string(path).map_or(json!({}), |text| serde_json::from_str(&text).unwrap())
}

#[test]
fn a_tool_call_s_end_or_a_prompt_gives_the_main_agent_its_session_s_notice_as_additional_context() {
    let yard = kept("s1", &["It merged as 3e3e3e3e3e."]);
    let answered = hook(&yard, &tool_end(&yard, "s1", None), None);
    let output = &answered["hookOutput"]["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PostToolUse", "{answered}");
    assert_eq!(
        context(&answered),
        Some(told("It merged as 3e3e3e3e3e.").as_str())
    );
    let yard = kept("s1", &["It was sent back to Specify."]);
    let mut prompted = input(&yard, "UserPromptSubmit", "s1");
    prompted["prompt"] = json!("Go on.");
    let answered = hook(&yard, &prompted, None);
    let output = &answered["hookOutput"]["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "UserPromptSubmit", "{answered}");
    let given = context(&answered).unwrap();
    assert!(
        given.ends_with(&told("It was sent back to Specify.")),
        "{given}"
    );
}

#[test]
fn a_session_start_gives_the_notices_after_the_briefing_and_the_line_that_tells_it_to_read() {
    let yard = kept("s1", &["It merged as 3e3e3e3e3e."]);
    let briefing = yard.read("s1", &["--context"])["context"]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut start = input(&yard, "SessionStart", "s1");
    start["source"] = json!("resume");
    let answered = hook(&yard, &start, None);
    let notice = told("It merged as 3e3e3e3e3e.");
    assert_eq!(
        context(&answered),
        Some(format!("{briefing}\n{FOOTER}\n\n{notice}").as_str())
    );
}

#[test]
fn each_notice_is_given_once_at_the_first_hook_of_its_session_and_kept_no_longer() {
    let yard = kept("s1", &["It merged as 3e3e3e3e3e."]);
    let first = hook(&yard, &tool_end(&yard, "s1", None), None);
    assert!(context(&first).is_some(), "{first}");
    assert_eq!(still_kept(&yard).get("s1"), None);
    let second = hook(&yard, &tool_end(&yard, "s1", None), None);
    assert_eq!(context(&second), None, "{second}");
}

#[test]
fn the_notices_kept_for_one_session_are_given_together_the_oldest_first() {
    let yard = kept(
        "s1",
        &["It merged as 3e3e3e3e3e.", "Every sub-assembly merged."],
    );
    let answered = hook(&yard, &tool_end(&yard, "s1", None), None);
    let both = format!(
        "{}\n\n{}",
        told("It merged as 3e3e3e3e3e."),
        told("Every sub-assembly merged.")
    );
    assert_eq!(context(&answered), Some(both.as_str()));
}

#[test]
fn a_notice_kept_for_a_session_is_given_at_a_hook_of_the_session_that_continues_it() {
    let yard = kept("s1", &["It merged as 3e3e3e3e3e."]);
    let continued = yard.run(&["continue", "--session", "s9", "--from", "s1"]);
    assert!(continued.status.success());
    let answered = hook(&yard, &tool_end(&yard, "s9", None), None);
    assert_eq!(
        context(&answered),
        Some(told("It merged as 3e3e3e3e3e.").as_str())
    );
}

#[test]
fn a_subagent_s_hook_gives_no_notice_and_leaves_each_notice_kept() {
    let yard = kept("s1", &["It merged as 3e3e3e3e3e."]);
    let before = still_kept(&yard);
    let answered = hook(&yard, &tool_end(&yard, "s1", Some("worker")), None);
    assert_eq!(context(&answered), None, "{answered}");
    assert_eq!(still_kept(&yard), before);
}

#[test]
fn a_notice_kept_for_another_session_is_left_to_that_session() {
    let yard = kept("s2", &["It merged as 3e3e3e3e3e."]);
    let before = still_kept(&yard);
    let answered = hook(&yard, &tool_end(&yard, "s1", None), None);
    assert_eq!(context(&answered), None, "{answered}");
    assert_eq!(still_kept(&yard), before);
}

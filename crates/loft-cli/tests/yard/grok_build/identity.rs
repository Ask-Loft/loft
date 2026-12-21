//! Whom a session start names: the client by its own fields, the session by its native id under
//! that client's host, and the main agent alone.

use serde_json::{Value, json};

use super::{TERMINAL, WINDOW, context, refused, reply, terminal, untouched, window, with};
use crate::common::yard::claude;
use crate::common::yard::{ASK, Yard};
use crate::yard::codex;

/// The callers whose reads of the branch's Yard Log are recorded, each with its revision.
fn readers(yard: &Yard) -> Value {
    let read = yard.home_file("last-read.json");
    let logs: Vec<&Value> = read.as_object().unwrap().values().collect();
    assert_eq!(logs.len(), 1, "{read}");
    logs[0].clone()
}

/// Session ids no caller can have, with none at all.
fn invalid_sessions() -> Vec<Option<Value>> {
    let long = "s".repeat(129);
    let words = [
        "",
        " ",
        "../outside",
        ".hidden",
        "a/b",
        "a~b",
        "SECRET id",
        "a\nb",
        long.as_str(),
    ];
    let words = words.into_iter().map(|word| Some(json!(word)));
    let others = [
        json!(null),
        json!(7),
        json!(true),
        json!(["s2"]),
        json!({"id": "s2"}),
    ];
    words.chain(others.map(Some)).chain([None]).collect()
}

#[test]
fn the_agents_window_s_session_is_its_session_id_or_its_conversation_id() {
    for absent in [None, Some("session_id"), Some("conversation_id")] {
        let yard = Yard::new();
        yard.write("s1", ASK, &[]);
        let mut hook = window(&yard, "a-conversation");
        if let Some(absent) = absent {
            hook = with(hook, &[(absent, None)]);
        }
        let text = context(&yard, &hook);
        assert!(
            text.contains("--host grok-build --session=a-conversation"),
            "{text}"
        );
        assert_eq!(readers(&yard), json!({"grok-build~a-conversation": 1}));
    }
}

#[test]
fn a_session_id_and_a_conversation_id_that_differ_are_refused_before_a_read() {
    untouched(|yard| {
        for (field, value) in [
            ("session_id", json!("another")),
            ("conversation_id", json!("another")),
            ("session_id", json!("S2")),
            ("conversation_id", json!(null)),
            ("session_id", json!("")),
        ] {
            refused(yard, &with(window(yard, "s2"), &[(field, Some(value))]));
        }
    });
}

#[test]
fn the_terminal_ui_s_aliases_may_be_absent_and_must_agree_where_they_are_given() {
    untouched(|yard| {
        let hook = terminal(yard, "s2");
        assert_eq!(reply(yard, &hook), json!({}));
        for absent in ["hook_event_name", "session_id"] {
            assert_eq!(
                reply(yard, &with(hook.clone(), &[(absent, None)])),
                json!({})
            );
        }
        for (field, value) in [
            ("session_id", json!("another")),
            ("session_id", json!(null)),
            ("session_id", json!("")),
            ("hook_event_name", json!("sessionStart")),
            ("hook_event_name", json!("SessionEnd")),
            ("hook_event_name", json!("PreToolUse")),
            ("hook_event_name", json!(null)),
            ("hook_event_name", json!("")),
        ] {
            refused(yard, &with(hook.clone(), &[(field, Some(value))]));
        }
        // An alias that names a session start does not make one of another event.
        for name in ["session_end", "pre_tool_use"] {
            let event = ("hookEventName", Some(json!(name)));
            refused(yard, &with(hook.clone(), &[event]));
        }
        // Only words written as the client writes an event have an alias in capitals: any other
        // name is not the event its alias names.
        for name in [
            "session__start",
            "session_start_",
            "session_Start",
            "Session_start",
            "sessionStart",
            "session-start",
            "session_start__",
        ] {
            let event = ("hookEventName", Some(json!(name)));
            refused(yard, &with(hook.clone(), &[event]));
        }
        for (name, alias) in [
            ("session_2start", "Session2start"),
            ("pre__tool_use", "PreToolUse"),
        ] {
            let fields = [
                ("hookEventName", Some(json!(name))),
                ("hook_event_name", Some(json!(alias))),
            ];
            refused(yard, &with(hook.clone(), &fields));
        }
    });
}

#[test]
fn a_host_the_hook_names_does_not_change_the_caller() {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let names = ["host", "provider", "adapter", "agent_host", "client"];
    let fields = names.map(|name| (name, Some(json!("claude-code"))));
    let text = context(&yard, &with(window(&yard, "s2"), &fields));
    assert!(text.contains("--host grok-build --session=s2"), "{text}");
    assert!(!text.contains("claude-code"), "{text}");
    assert_eq!(readers(&yard), json!({"grok-build~s2": 1}));
}

#[test]
fn one_session_id_in_both_clients_claude_code_and_codex_is_four_callers_with_revisions_apart() {
    let yard = Yard::new();
    let note = |id: &str| {
        let note = json!([{"id": id, "kind": "note", "stage": "shape", "markdown": id}]);
        yard.write("writer", &note.to_string(), &[]);
    };
    yard.write("writer", ASK, &[]);
    context(&yard, &window(&yard, "same"));
    note("n1");
    assert_eq!(reply(&yard, &terminal(&yard, "same")), json!({}));
    yard.read("same", &["--host", TERMINAL, "--mark-read"]);
    note("n2");
    let mut start = claude::input(&yard, "SessionStart", "same");
    start["source"] = json!("startup");
    assert!(claude::context(&claude::hook(&yard, &start, None)).is_some());
    note("n3");
    let mut start = codex::event(&yard, "SessionStart");
    start["session_id"] = json!("same");
    codex::hook(&yard, &start);
    assert_eq!(
        readers(&yard),
        json!({"grok-build~same": 1, "grok-build-tui~same": 2, "same": 3, "codex~same": 4})
    );
    for (host, revision) in [(WINDOW, 1), (TERMINAL, 2), ("claude-code", 3), ("codex", 4)] {
        let read = yard.read("same", &["--host", host]);
        assert_eq!(read["lastRead"], revision, "{host}");
    }
}

#[test]
fn a_missing_or_invalid_session_id_is_refused_before_anything_changes() {
    untouched(|yard| {
        for id in invalid_sessions() {
            let alone = [("conversation_id", None), ("session_id", id.clone())];
            refused(yard, &with(window(yard, "s2"), &alone));
            let alone = [("session_id", None), ("conversation_id", id.clone())];
            refused(yard, &with(window(yard, "s2"), &alone));
            let both = [("session_id", id.clone()), ("conversation_id", id.clone())];
            refused(yard, &with(window(yard, "s2"), &both));
            let alone = [("session_id", None), ("sessionId", id.clone())];
            refused(yard, &with(terminal(yard, "s2"), &alone));
            let both = [("session_id", id.clone()), ("sessionId", id)];
            refused(yard, &with(terminal(yard, "s2"), &both));
        }
    });
}

#[test]
fn fields_of_both_clients_in_one_hook_are_refused() {
    untouched(|yard| {
        let of_window = [
            ("conversation_id", json!("s2")),
            ("workspace_roots", json!([super::root(yard)])),
            ("is_background_agent", json!(false)),
        ];
        for (field, value) in of_window {
            refused(yard, &with(terminal(yard, "s2"), &[(field, Some(value))]));
        }
        let of_terminal = [
            ("hookEventName", json!("session_start")),
            ("sessionId", json!("s2")),
            ("workspaceRoot", json!(super::root(yard))),
        ];
        for (field, value) in of_terminal {
            refused(yard, &with(window(yard, "s2"), &[(field, Some(value))]));
        }
    });
}

#[test]
fn a_background_agent_or_an_uncertain_one_gets_no_context_and_marks_nothing_read() {
    untouched(|yard| {
        let background = |value| with(window(yard, "s2"), &[("is_background_agent", value)]);
        assert_eq!(reply(yard, &background(Some(json!(true)))), json!({}));
        assert_eq!(reply(yard, &background(None)), json!({}), "unsaid");
        for value in [json!(null), json!("false"), json!(0)] {
            refused(yard, &background(Some(value)));
        }
        for field in [
            "agent_id",
            "subagent_id",
            "parent_conversation_id",
            "parent_session_id",
        ] {
            let named = with(window(yard, "s2"), &[(field, Some(json!("another")))]);
            assert_eq!(reply(yard, &named), json!({}), "{field}");
        }
    });
}

//! What the command takes and prints: the provider it is given, its native and its versioned
//! reply, and how it refuses what is no hook of a client it knows.

use serde_json::{Value, json};

use super::{HOOK, SECRET, kept, open, piped, reply, terminal, untouched, window, with};
use crate::common::schema::violations;
use crate::common::yard::{Yard, document};
use crate::common::{stderr, stdout};

#[test]
fn a_missing_or_unknown_provider_exits_2_and_changes_nothing() {
    untouched(|yard| {
        let hook = window(yard, "s2").to_string();
        for provider in [
            &["hook"][..],
            &["hook", "--provider"],
            &["hook", "--provider", ""],
            &["hook", "--provider", "codex"],
            &["hook", "--provider", "grok-build-tui"],
            &["hook", "--provider", "Grok-Build"],
        ] {
            let output = yard.run_with(provider, &hook);
            assert_eq!(output.status.code(), Some(2), "{provider:?}");
            assert!(stderr(&output).contains("--provider"), "{provider:?}");
            assert_eq!(stdout(&output), "", "{provider:?}");
        }
    });
}

#[test]
fn the_default_output_is_the_native_reply_alone_and_json_wraps_the_same_object() {
    let yard = open();
    for (hook, empty) in [(window(&yard, "s2"), false), (terminal(&yard, "s2"), true)] {
        // The first start marks the revision read, which the briefings after it all tell alike.
        reply(&yard, &hook);
        let native = piped(&yard, hook.to_string().as_bytes(), &[]);
        assert!(native.status.success(), "{}", stderr(&native));
        let native: Value = serde_json::from_slice(&native.stdout).unwrap();
        let names: Vec<&String> = native.as_object().unwrap().keys().collect();
        let expected: &[&str] = if empty { &[] } else { &["additional_context"] };
        assert_eq!(names, expected);
        for source in [&[][..], &["--input", "-"]] {
            let args = [source, &["--format", "json"]].concat();
            let output = piped(&yard, hook.to_string().as_bytes(), &args);
            assert!(output.status.success(), "{}", stderr(&output));
            assert_eq!(
                document("hook", &output),
                json!({"schema": "loft-yard-hook/2", "outcome": "handled",
                    "hookOutput": native, "errors": []})
            );
        }
        assert_eq!(reply(&yard, &hook), native, "from a file");
    }
}

#[test]
fn the_schema_holds_each_client_s_own_replies_alone_and_no_error_that_carries_a_reply() {
    let schema: Value = serde_json::from_str(crate::schema_json!("yard-hook")).unwrap();
    let handled = |output: Value| {
        json!({"schema": "loft-yard-hook/2", "outcome": "handled",
            "hookOutput": output, "errors": []})
    };
    for output in [
        json!({}),
        json!({"additional_context": "Yard"}),
        json!({"continue": true}),
        json!({"permission": "allow"}),
        json!({"permission": "deny", "user_message": "Why", "agent_message": "Why"}),
        json!({"decision": "deny", "reason": "Why"}),
    ] {
        assert_eq!(violations(&handled(output), &schema), Vec::<String>::new());
    }
    for output in [
        // The context of GitHub Copilot is spelled its own way, and never beside a reply of these.
        json!({"additional_context": "Yard", "additionalContext": "Yard"}),
        json!({"continue": true, "additionalContext": "Yard"}),
        json!({"permission": "allow", "additionalContext": "Yard"}),
        json!({"decision": "deny", "reason": "Why", "additionalContext": "Yard"}),
        json!({"additional_context": 3}),
        json!({"additional_context": "Yard", "env": {}}),
        json!({"continue": false}),
        json!({"permission": "ask"}),
        json!({"permission": "deny"}),
        json!({"permission": "deny", "user_message": "Why"}),
        json!({"permission": "allow", "agent_message": "Why"}),
        json!({"permission": "allow", "decision": "deny", "reason": "Why"}),
        json!({"decision": "allow"}),
        json!({"decision": "deny"}),
        json!([]),
    ] {
        assert_ne!(violations(&handled(output), &schema), Vec::<String>::new());
    }
    let mut failed = json!({"schema": "loft-yard-hook/2", "outcome": "error", "errors": []});
    assert_eq!(violations(&failed, &schema), Vec::<String>::new());
    failed["hookOutput"] = json!({});
    assert_ne!(violations(&failed, &schema), Vec::<String>::new());
}

/// What the command says of any input that holds no JSON object it can read.
const UNREADABLE: &str = "the hook is no JSON object that can be read\n";

#[test]
fn malformed_input_exits_1_with_no_native_reply_and_no_error_holds_the_payload() {
    untouched(|yard| {
        for input in [
            &b""[..],
            b"SECRET",
            b"{\"prompt\": \"SECRET\"",
            b"{\"SECRET\": 01}",
            b"\"SECRET\"",
            b"[{\"prompt\": \"SECRET\"}]",
            b"null",
            b"{} SECRET",
            b"{\"prompt\": \"SECRET \xff\"}",
        ] {
            let native = piped(yard, input, &[]);
            assert_eq!(native.status.code(), Some(1), "{input:?}");
            assert_eq!(stdout(&native), "", "{input:?}");
            assert_eq!(stderr(&native), UNREADABLE, "{input:?}");
            let output = piped(yard, input, &["--format", "json"]);
            assert_eq!(output.status.code(), Some(1), "{input:?}");
            let document = document("hook", &output);
            assert_eq!(document["outcome"], "error", "{input:?}");
            assert!(document.get("hookOutput").is_none(), "{input:?}");
            assert!(!document.to_string().contains(SECRET), "{document}");
        }
        // An object that names no event is one it can read.
        for input in [json!({}), json!({"prompt": "SECRET"})] {
            super::refused(yard, &input);
        }
    });
}

/// The hook `whole` as raw JSON whose fields are followed by `more`, raw as well.
fn followed(whole: &Value, more: &str) -> String {
    let whole = whole.to_string();
    format!("{}, {more}}}", whole.strip_suffix('}').unwrap())
}

#[test]
fn a_field_given_twice_is_refused_before_a_read_whatever_its_values_and_however_it_is_spelled() {
    untouched(|yard| {
        let (window, terminal) = (window(yard, "s2"), terminal(yard, "s2"));
        let root = json!(super::root(yard));
        let of_window = [
            r#""conversation_id": "two""#.to_owned(),
            r#""conversation_id": "s2""#.to_owned(),
            r#""conversation\u005fid": "s2""#.to_owned(),
            r#""\u0063onversation_id": "two""#.to_owned(),
            r#""session_id": "s2""#.to_owned(),
            r#""is_background_agent": false"#.to_owned(),
            r#""hook_event_name": "sessionStart""#.to_owned(),
            format!(r#""workspace_roots": [{root}]"#),
            r#""SECRET": 1, "SECRET": 1"#.to_owned(),
            r#""SECRET": 1, "\u0053ECRET": "SECRET""#.to_owned(),
        ];
        let of_terminal = [
            r#""sessionId": "s2""#.to_owned(),
            r#""session\u0049d": "two""#.to_owned(),
            r#""hookEventName": "session_start""#.to_owned(),
            format!(r#""cwd": {root}"#),
            format!(r#""workspaceRoot": {root}"#),
        ];
        let of_window = of_window.iter().map(|more| followed(&window, more));
        let of_terminal = of_terminal.iter().map(|more| followed(&terminal, more));
        let others = [
            // The first conversation is a background agent's, the last is not.
            format!(
                r#"{{"hook_event_name": "sessionStart", "conversation_id": "one",
                "conversation_id": "two", "workspace_roots": [{root}],
                "is_background_agent": true, "is_background_agent": false}}"#
            ),
            // An event no client serves is no reason to pass over it.
            r#"{"hook_event_name": "preCompact", "hook_event_name": "preCompact"}"#.to_owned(),
        ];
        for hook in of_window.chain(of_terminal).chain(others) {
            let native = piped(yard, hook.as_bytes(), &[]);
            let from_input = piped(yard, hook.as_bytes(), &["--format", "json"]);
            let from_file = yard.run_with(&HOOK, &hook);
            for output in [&native, &from_input, &from_file] {
                assert_eq!(output.status.code(), Some(1), "{hook}: {}", stdout(output));
                assert_eq!(stderr(output), "the hook gives a field twice\n", "{hook}");
                assert!(!stdout(output).contains(SECRET), "{}", stdout(output));
            }
            assert_eq!(stdout(&native), "", "{hook}");
            for output in [&from_input, &from_file] {
                let document = document("hook", output);
                assert_eq!(document["outcome"], "error", "{hook}");
                assert_eq!(
                    document["errors"][0]["message"],
                    "the hook gives a field twice"
                );
            }
        }
        // A name repeated within any object of the hook is refused alike, whatever its event, and
        // one name in two objects is no repetition.
        let other = [
            ("hookEventName", Some(json!("notification"))),
            ("hook_event_name", None),
        ];
        let other = with(terminal, &other);
        for (more, code) in [
            (r#""detail": {"a": 1, "a": 2}"#, 1),
            (r#""detail": {"a": 1}, "other": {"a": 1}"#, 0),
        ] {
            let output = piped(yard, followed(&other, more).as_bytes(), &[]);
            assert_eq!(output.status.code(), Some(code), "{more}");
        }
    });
}

#[test]
fn an_event_neither_client_serves_answers_an_empty_object_and_reads_and_records_nothing() {
    untouched(|yard| {
        for name in ["preCompact", "afterFileEdit", "SessionStart", "PreToolUse"] {
            let event = ("hook_event_name", Some(json!(name)));
            let whole = with(window(yard, "s2"), &[event]);
            assert_eq!(reply(yard, &whole), json!({}), "{name}");
            // Such an event names what it likes beside itself.
            assert_eq!(reply(yard, &json!({"hook_event_name": name})), json!({}));
        }
        for (name, alias) in [
            ("pre_compact", Some("PreCompact")),
            ("subagent_start", Some("SubagentStart")),
            ("notification", None),
            ("sessionStart", None),
            ("preToolUse", None),
            ("SessionStart", Some("SessionStart")),
            ("notification", Some("Notification")),
            ("notification", Some("notification")),
        ] {
            let fields = [
                ("hookEventName", Some(json!(name))),
                ("hook_event_name", alias.map(|alias| json!(alias))),
            ];
            let hook = with(terminal(yard, "s2"), &fields);
            assert_eq!(reply(yard, &hook), json!({}), "{name}");
        }
    });
}

#[test]
fn an_event_whose_name_is_no_name_is_refused() {
    let long = "a".repeat(65);
    untouched(|yard| {
        for name in [
            json!(null),
            json!(3),
            json!(["sessionStart"]),
            json!(""),
            json!("SECRET event"),
            json!("sessionStart\n"),
            json!("3start"),
            json!(long),
        ] {
            let window = with(
                window(yard, "s2"),
                &[("hook_event_name", Some(name.clone()))],
            );
            super::refused(yard, &window);
            let terminal = with(terminal(yard, "s2"), &[("hookEventName", Some(name))]);
            super::refused(yard, &terminal);
        }
    });
}

#[test]
fn an_input_file_that_cannot_be_read_exits_1_since_a_hook_s_2_would_block_its_client() {
    let yard = Yard::new();
    let before = kept(&yard);
    let mut args = HOOK.to_vec();
    args.extend(["--input", "SECRET.json"]);
    let output = yard.run(&args);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), UNREADABLE);
    assert!(!stdout(&output).contains(SECRET), "{}", stdout(&output));
    assert_eq!(document("hook", &output)["outcome"], "error");
    assert_eq!(kept(&yard), before);
}

#[test]
fn the_provider_reaches_a_tree_and_yard_log_only_through_the_yard_translator() {
    let sources = crate::common::workspace().join("crates/loft-cli/src/yard/hosts/grok_build");
    let read = |name: &str| std::fs::read_to_string(sources.join(name)).unwrap();
    let mut reached = 0;
    // What a call names is read by the words every provider shares; only the session's own file
    // and its way to the page server lie beyond the translator, in a module of their own.
    for (name, admitted) in [
        ("mod.rs", &["hosts::translator::"][..]),
        (
            "admission.rs",
            &["caller::Continuations;", "failure::Failure;"],
        ),
        ("hook.rs", &["hosts::translator::", "hosts::native;"]),
        ("place.rs", &["hosts::translator::", "hosts::native::{"]),
        ("fields.rs", &["hosts::native::{"]),
        (
            "call.rs",
            &[
                "hosts::translator::",
                "session::consult::",
                "working_tree::real;",
            ],
        ),
    ] {
        let text = read(name);
        for part in text.split("crate::yard::").skip(1) {
            let admitted = admitted.iter().any(|path| part.starts_with(path));
            assert!(admitted, "{name}: {part}");
        }
        for other in [
            "yardlog_store",
            "loftspec",
            "std::fs",
            "std::process",
            "guard::",
            "super::super",
        ] {
            assert!(!text.contains(other), "{name}: {other}");
        }
        reached += text.matches("translator::briefing(").count();
        reached += text.matches(".acts()").count();
    }
    // What Yard Client does is asked where a prompt asks for it, and where the agent works.
    assert_eq!(reached, 3, "two checks of the tree and one briefing");
    let session = read("session.rs");
    for other in [
        "yardlog::log",
        "yardlog_store::git",
        "loftspec",
        "guard::",
        "Command",
    ] {
        assert!(!session.contains(other), "{other}");
    }
}

//! What the command takes from the Copilot runtime and prints for it: the objects both clients send,
//! the native and the versioned reply, and the inputs that are no hook of the runtime.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{
    HOOK, answered, but, context, open, refused, reply, root, run_under, start, untouched, with,
};
use crate::common::schema::violations;
use crate::common::yard::{Yard, document};
use crate::common::{stderr, stdout};

/// What each client sent for a start, a prompt, a tool call and an end of session `s2` in the scratch
/// tree, by the client's name and version.
fn captured(yard: &Yard) -> BTreeMap<String, [Value; 4]> {
    let text = include_str!("captured.json").replace("SESSION", "s2");
    // A path is written as JSON writes it, whose quotes the text holds already.
    let dir = json!(root(yard)).to_string();
    serde_json::from_str(&text.replace("CWD", dir.trim_matches('"'))).unwrap()
}

#[test]
fn both_clients_captured_starts_are_briefed_and_their_other_events_are_answered_with_nothing() {
    let yard = open();
    let clients = captured(&yard);
    assert_eq!(clients.len(), 2);
    for (client, [start, prompt, tool, end]) in clients {
        let text = context(&yard, &start);
        assert!(text.contains("Yard Log is open, at revision 1"), "{text}");
        for hook in [prompt, tool, end] {
            assert_eq!(reply(&yard, &hook), json!({}), "{client}: {hook}");
        }
    }
}

#[test]
fn the_default_output_is_the_native_reply_alone_and_json_wraps_it_in_the_second_version() {
    let yard = open();
    let hook = start(&yard, "s2");
    // The first start marks the revision read, which the briefings after it all tell alike.
    context(&yard, &hook);
    let input = yard.scratch.home().join("native.json");
    std::fs::write(&input, hook.to_string()).unwrap();
    let mut command = yard.scratch.command(Some(&yard.git), &yard.clock);
    command.arg("yard").args(HOOK).arg("--input").arg(input);
    let native = command.output().unwrap();
    assert!(native.status.success(), "{}", stderr(&native));
    let native: Value = serde_json::from_slice(&native.stdout).unwrap();
    assert!(native["additionalContext"].is_string(), "{native}");
    assert_eq!(
        document("hook", &run_under(&yard, &hook, &[])),
        json!({"schema": "loft-yard-hook/2", "outcome": "handled",
            "hookOutput": native, "errors": []})
    );
}

#[test]
fn the_schema_takes_the_context_of_either_provider_and_no_mixture_of_their_fields() {
    let schema: Value = serde_json::from_str(crate::schema_json!("yard-hook")).unwrap();
    let broken = |version: &str, output: &Value| {
        let handled = json!({"schema": version, "outcome": "handled",
            "hookOutput": output, "errors": []});
        !violations(&handled, &schema).is_empty()
    };
    let context = json!({"additionalContext": "Yard"});
    let grok = [
        json!({"additional_context": "Yard"}),
        json!({"continue": true}),
        json!({"permission": "allow"}),
        json!({"permission": "deny", "user_message": "Why", "agent_message": "Why"}),
        json!({"decision": "deny", "reason": "Why"}),
    ];
    for output in grok.iter().chain([&context, &json!({})]) {
        assert!(!broken("loft-yard-hook/2", output), "{output}");
        assert!(broken("loft-yard-hook/1", output), "{output}");
    }
    for mut output in grok {
        output["additionalContext"] = json!("Yard");
        assert!(broken("loft-yard-hook/2", &output), "{output}");
    }
    for output in [
        json!({"additionalContext": 3}),
        json!({"additionalContext": null}),
        json!({"additionalContext": "Yard", "modifiedPrompt": "x"}),
    ] {
        assert!(broken("loft-yard-hook/2", &output), "{output}");
    }
}

#[test]
fn an_event_the_provider_does_not_serve_is_answered_with_nothing_and_reads_and_records_nothing() {
    untouched(|yard| {
        for name in [
            "SessionEnd",
            "PreToolUse",
            "Stop",
            "SubagentStart",
            "PreCompact",
            // The names of the camelCase registrations and of Grok Build's clients.
            "sessionStart",
            "userPromptSubmitted",
            "beforeSubmitPrompt",
            "session_start",
        ] {
            let hook = but(&start(yard, "s2"), "hook_event_name", name);
            assert_eq!(reply(yard, &hook), json!({}), "{name}");
            // Such an event names what it likes beside itself.
            let alone = json!({"hook_event_name": name, "session_id": 3, "cwd": "SECRET"});
            assert_eq!(reply(yard, &alone), json!({}), "{name}");
        }
    });
}

#[test]
fn an_object_that_is_no_hook_of_a_pascal_case_registration_is_refused() {
    untouched(|yard| {
        let dir = root(yard);
        for hook in [
            json!({}),
            json!([]),
            json!("SECRET"),
            json!({"prompt": "SECRET"}),
            // What the runtime sends for a camelCase registration names no event.
            json!({"sessionId": "s2", "timestamp": 1, "cwd": dir, "source": "new",
                "initialPrompt": "SECRET"}),
            json!({"sessionId": "s2", "timestamp": 1, "cwd": dir, "prompt": "Use Yard"}),
            // A start of Grok Build's Terminal UI without its alias.
            json!({"hookEventName": "session_start", "sessionId": "s2", "cwd": dir,
                "workspaceRoot": dir, "source": "new"}),
        ] {
            refused(yard, &hook);
        }
    });
}

#[test]
fn a_field_given_twice_or_broken_json_is_refused_without_the_payload() {
    untouched(|yard| {
        let whole = start(yard, "s2").to_string();
        let whole = whole.strip_suffix('}').unwrap();
        let input = yard.scratch.home().join("raw.json");
        for raw in [
            format!(r#"{whole}, "session_id": "s2"}}"#),
            format!(r#"{whole}, "session\u005fid": "s3"}}"#),
            format!(r#"{whole}, "SECRET": {{"SECRET": 1, "SECRET": 2}}}}"#),
            whole.to_owned(),
        ] {
            std::fs::write(&input, &raw).unwrap();
            let args = [&HOOK[..], &["--input", input.to_str().unwrap()]].concat();
            super::assert_refused(&yard.run(&args), &raw);
        }
    });
}

#[test]
fn nothing_private_a_hook_holds_reaches_a_reply_a_diagnostic_or_what_yard_keeps() {
    let yard = open();
    let transcript = yard.scratch.home().join("transcript.jsonl");
    std::fs::write(&transcript, "SECRET transcript").unwrap();
    let private = [
        ("transcript_path", Some(json!(transcript))),
        ("SECRET_field", Some(json!({"SECRET": ["SECRET"]}))),
        ("host", Some(json!("SECRET"))),
    ];
    let asking = super::prompt(&yard, "s2", "Use Yard\nSECRET plan");
    for hook in [start(&yard, "s2"), asking] {
        let hook = with(hook, &private);
        let output = run_under(&yard, &hook, &[]);
        answered(&output);
        for said in [stdout(&output), stderr(&output)] {
            assert!(!said.contains("SECRET"), "{said}");
        }
        for field in ["session_id", "cwd"] {
            refused(
                &yard,
                &with(hook.clone(), &[(field, Some(json!("SECRET ")))]),
            );
        }
    }
    for files in crate::yard::grok_build::kept(&yard) {
        for (path, held) in files {
            let held = String::from_utf8_lossy(&held).into_owned();
            assert!(!held.contains("SECRET"), "{path}: {held}");
        }
    }
}

#[test]
fn the_provider_reaches_a_tree_and_yard_log_only_through_the_yard_translator() {
    let sources = crate::common::workspace().join("crates/loft-cli/src/yard/hosts/github_copilot");
    let files = std::fs::read_dir(&sources).unwrap();
    let read = |path| std::fs::read_to_string(path).unwrap();
    let texts: Vec<String> = files.map(|file| read(file.unwrap().path())).collect();
    assert_eq!(texts.len(), 2, "a new file is to be held to this too");
    let text = texts.concat();
    for part in text.split("crate::yard::").skip(1) {
        let admitted = ["failure::Failure;", "hosts::native::{"];
        let admitted = admitted.iter().any(|path| part.starts_with(path));
        assert!(admitted, "{part}");
    }
    for other in [
        "yardlog_store",
        "loftspec",
        "std::fs",
        "std::process",
        "session::",
        "guard",
    ] {
        assert!(!text.contains(other), "{other}");
    }
    assert_eq!(text.matches(".acts()").count(), 1);
    assert_eq!(text.matches("translator::briefing(").count(), 1);
    // What the providers share knows no tree and no Yard Log either, and joins the page server.
    let shared = read(sources.with_file_name("native.rs"));
    for part in shared.split("crate::yard::").skip(1) {
        assert!(part.starts_with("serve;"), "{part}");
    }
    for other in [
        "yardlog_store",
        "loftspec",
        "std::fs",
        "std::process",
        "acts(",
        "briefing(",
        "guard",
    ] {
        assert!(!shared.contains(other), "{other}");
    }
}

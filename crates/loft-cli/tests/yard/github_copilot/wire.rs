//! What the command takes from the Copilot runtime and prints for it: the objects both clients send,
//! the native and the versioned reply, and the inputs that are no hook of the runtime.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::native::captured;
use super::{
    HOOK, answered, but, context, open, refused, reply, root, run_under, start, untouched, with,
};
use crate::common::yard::document;
use crate::common::{stderr, stdout};
use crate::yard::grok_build::{SECRET, keeps_none_of};

#[test]
fn both_clients_captured_starts_are_briefed_and_their_other_events_are_answered_with_nothing() {
    let yard = open();
    let clients = captured(&yard, "s2");
    assert_eq!(clients.len(), 2);
    for (client, sent) in clients {
        let (start, others) = sent.split_first().unwrap();
        let text = context(&yard, start);
        assert!(text.contains("Yard Log is open, at revision 1"), "{text}");
        assert_eq!(others.len(), 7, "{client}");
        for hook in others {
            assert_eq!(reply(&yard, hook), json!({}), "{client}: {hook}");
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
fn an_event_the_provider_does_not_serve_is_answered_with_nothing_and_reads_and_records_nothing() {
    untouched(|yard| {
        for name in [
            "SubagentStart",
            "SubagentStop",
            "PreCompact",
            "Notification",
            "ErrorOccurred",
            "PermissionRequest",
            // The names of the camelCase registrations and of Grok Build's clients.
            "sessionStart",
            "userPromptSubmitted",
            "preToolUse",
            "agentStop",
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
    keeps_none_of(&yard, &[SECRET]);
}

/// The code of each Rust file of the directory `dir` of the hosts' adapters, by its path from there, with
/// no comment.
fn sources(dir: &str) -> BTreeMap<String, String> {
    let dir = crate::common::workspace()
        .join("crates/loft-cli/src/yard/hosts")
        .join(dir);
    let code = |text: String| {
        let lines = text.lines().map(str::trim_start);
        let lines = lines.filter(|line| !line.starts_with("//"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let files = crate::common::sources(&dir).into_iter();
    files
        .map(|file| {
            let text = std::fs::read_to_string(&file).unwrap();
            let path = file.strip_prefix(&dir).unwrap().to_str().unwrap();
            (path.replace('\\', "/"), code(text))
        })
        .collect()
}

#[test]
fn the_provider_reaches_a_tree_and_yard_log_only_through_the_yard_translator() {
    let mut own = sources("github_copilot");
    // What tests that file by itself is no part of the provider.
    own.remove("usage/tests.rs").unwrap();
    let names: Vec<&String> = own.keys().collect();
    // A new file is to be held to this too.
    let known = [
        "call.rs", "hook.rs", "mod.rs", "state.rs", "turns.rs", "usage.rs",
    ];
    assert_eq!(names, known);
    let text = own.into_values().collect::<Vec<_>>().concat();
    for part in text.split("crate::yard::").skip(1) {
        let admitted = [
            "failure::Failure;",
            "hosts::native::",
            "hosts::translator::{Code, Ended, Files, Launch, Work};",
            "hosts::translator::Counters;",
            "hosts::translator::Scene;",
        ];
        let admitted = admitted.iter().any(|path| part.starts_with(path));
        assert!(admitted, "{part}");
    }
    for other in [
        "yardlog_store",
        "loftspec",
        "std::fs",
        "std::process",
        "yard::session",
        "adapter_state",
        "outbox",
        "guard",
    ] {
        assert!(!text.contains(other), "{other}");
    }
    // What Yard Client does is asked once, with what the prompt links.
    assert_eq!(text.matches(".heard(").count(), 1);
    assert_eq!(text.matches(".acts()").count(), 0);
    assert_eq!(text.matches("translator::briefing(").count(), 1);
}

#[test]
fn the_provider_asks_the_runtime_s_database_for_one_table_and_no_words_and_writes_none() {
    let asks = &sources("github_copilot")["usage.rs"];
    let tables = asks.split("FROM ").skip(1);
    let tables: BTreeSet<&str> = tables
        .map(|from| from.split([' ', '\n', '(']).next().unwrap())
        .collect();
    // `timed` stands for rows of the one table, by the names of their columns.
    let known = [
        "main.assistant_usage_events",
        "main.sqlite_schema",
        "pragma_table_xinfo",
        "timed",
    ];
    assert_eq!(tables, BTreeSet::from(known));
    for other in [
        "SELECT *",
        "user_message",
        "summary",
        "finish_reason",
        "details",
        "transcript",
        "INSERT",
        "UPDATE",
        "DELETE",
        "PRAGMA",
        "READ_WRITE",
        "CREATE",
    ] {
        assert!(!asks.contains(other), "{other}");
    }
}

#[test]
fn what_the_providers_share_names_no_host_and_judges_nothing_itself() {
    let shared = sources("native");
    for (file, text) in &shared {
        for other in [
            "yardlog_store::git",
            "loftspec",
            "std::process",
            "acts(",
            "session::guard",
            "judge_call",
            "github",
            "Copilot",
            "grok",
            "Grok",
            "host ==",
        ] {
            assert!(!text.contains(other), "{file}: {other}");
        }
    }
    // What reads a hook and tells an agent knows no tree and no file, and joins the page server.
    let telling = &shared["mod.rs"];
    for part in telling.split("crate::yard::").skip(1) {
        assert!(part.starts_with("serve;"), "{part}");
    }
    for other in ["yardlog_store", "std::fs", "briefing(", "guard"] {
        assert!(!telling.contains(other), "{other}");
    }
}

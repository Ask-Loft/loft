//! What each client's tool calls are read as: the command of a `Bash` call and the path of an `Edit`
//! or a `Write`, where the session works, and what a call that leaves something out, holds something
//! else or says two things comes to.

use std::fs;

use serde_json::{Value, json};

use super::native::{CLIENTS, all, waiting};
use super::{PROJECT_DIR, assert_refused, but, open, refused, root, run_under, untouched, with};
use crate::common::yard::Yard;
use crate::common::yard::events::merged;
use crate::yard::grok_build::SECRET;
use crate::yard::grok_build::native::Tool;

/// What the start of each call of session `s2` consults: the tool, `loft`, the reads and the edits.
fn consulted(yard: &Yard) -> Vec<Value> {
    let events = waiting(yard).into_iter();
    let starts = events.filter(|event| event["kind"] == "tool.start");
    starts
        .map(|start| json!([start["tool"], start["loft"], start["reads"], start["edits"]]))
        .collect()
}

#[test]
fn each_client_s_tools_are_the_command_or_the_edit_they_stand_for_from_where_the_session_works() {
    for client in CLIENTS {
        let mut yard = open();
        yard.git = yard.git.with_config("loft.guards", "record");
        fs::create_dir(yard.scratch.0.join("spec")).unwrap();
        let absolute = format!("{}/src/lib.rs", root(&yard));
        let below = format!("{}/spec", root(&yard));
        let begins = |yard: &Yard, call, tool| client.begins(yard, "s2", call, tool);
        let hooks = [
            begins(&yard, "one", Tool::Runs("loft check && cat spec/a.yaml")),
            begins(&yard, "two", Tool::Writes("spec/a.yaml")),
            begins(&yard, "three", Tool::Replaces(&absolute)),
            begins(&yard, "four", Tool::Searches("spec/a.yaml")),
        ];
        all(&yard, &hooks);
        let hooks = [
            begins(&yard, "five", Tool::Runs("cat a.yaml")),
            begins(&yard, "six", Tool::Replaces("a.yaml")),
        ];
        yard.git = yard.git.below("spec/");
        all(&yard, &hooks.map(|hook| but(&hook, "cwd", json!(below))));
        let spec = json!(["spec"]);
        assert_eq!(
            consulted(&yard),
            [
                json!(["Bash", ["check"], spec, null]),
                json!(["Write", null, null, spec]),
                json!(["Edit", null, null, ["code"]]),
                json!(["a_tool", null, null, null]),
                json!(["Bash", null, spec, null]),
                json!(["Edit", null, null, spec]),
            ],
            "{client:?}"
        );
    }
}

#[test]
fn a_call_whose_input_is_missing_or_malformed_names_no_path_and_no_command() {
    for client in CLIENTS {
        let yard = open();
        let runs = client.begins(&yard, "s2", "runs", Tool::Runs("cat spec/a.yaml"));
        let edits = client.begins(&yard, "s2", "edits", Tool::Replaces("spec/a.yaml"));
        let mut hooks = Vec::new();
        for (at, input) in [
            None,
            Some(json!(null)),
            Some(json!([])),
            Some(json!("spec/a.yaml")),
            Some(
                json!({"command": "cat spec/a.yaml", "path": "spec/a.yaml"})
                    .to_string()
                    .into(),
            ),
            Some(json!({})),
            Some(json!({"command": null, "path": null})),
            Some(json!({"command": 3, "path": 3})),
            Some(json!({"command": " ", "path": " "})),
            Some(json!({"command": ["cat", "spec/a.yaml"], "path": ["spec/a.yaml"]})),
            Some(json!({"description": "cat spec/a.yaml", "old_str": "spec/a.yaml"})),
        ]
        .into_iter()
        .enumerate()
        {
            for hook in [&runs, &edits] {
                let call = json!(format!("{}-{at}", hook["tool_use_id"].as_str().unwrap()));
                let own = [("tool_input", input.clone()), ("tool_use_id", Some(call))];
                hooks.push(with(hook.clone(), &own));
            }
        }
        // A tool no one names is any tool at all.
        hooks.push(with(edits.clone(), &[("tool_name", None)]));
        all(&yard, &hooks);
        let consulted = consulted(&yard);
        assert_eq!(consulted.len(), 22, "{client:?}");
        for seen in consulted {
            assert_eq!(
                seen.as_array().unwrap()[1..],
                [json!(null), json!(null), json!(null)]
            );
        }
    }
}

/// Asserts that `hook`, of one call, is refused once a second name of a field of it disagrees, or one
/// holds what is none of its kind.
fn says_two_things(yard: &Yard, hook: &Value) {
    for conflict in [
        json!({"toolName": "SECRET"}),
        json!({"toolName": null}),
        json!({"toolUseId": "SECRET"}),
        json!({"toolInput": {"path": "SECRET"}}),
        json!({"tool_name": 3}),
        json!({"tool_name": ["Edit"]}),
        json!({"tool_use_id": ["one"]}),
        json!({"sessionId": "SECRET"}),
        json!({"hookEventName": "Stop"}),
    ] {
        refused(yard, &merged(hook.clone(), &conflict));
    }
}

#[test]
fn a_call_that_says_two_things_is_refused_before_anything_changes() {
    untouched(|yard| {
        for client in CLIENTS {
            let begins = client.begins(yard, "s2", "one", Tool::Replaces("src/a.rs"));
            let ran = client.ran(yard, "s2", ("one", Tool::Runs("true")), &json!({}));
            let failed = client.failed(yard, "s2", "one", Tool::Runs("true"));
            for hook in [&begins, &ran, &failed] {
                says_two_things(yard, hook);
            }
            refused(yard, &but(&ran, "toolResult", json!({"exitCode": 0})));
            // One path given twice, however it is spelled, names two files to two readers.
            let twice = begins.to_string().replace(
                r#""path":"src/a.rs""#,
                r#""path":"src/a.rs","p\u0061th":"spec/SECRET""#,
            );
            assert!(twice.contains(SECRET), "{twice}");
            let input = yard.scratch.home().join("raw.json");
            fs::write(&input, &twice).unwrap();
            let args = [&super::HOOK[..], &["--input", input.to_str().unwrap()]].concat();
            assert_refused(&yard.run(&args), &twice);
        }
    });
}

/// Asserts that `hook` is refused with no valid session, and in no directory that exists.
fn names_no_caller(yard: &Yard, hook: &Value) {
    for session in [json!(null), json!(""), json!("../SECRET"), json!(3)] {
        refused(yard, &but(hook, "session_id", session));
    }
    let camel = [("session_id", None), ("sessionId", Some(json!("s2")))];
    refused(yard, &with(hook.clone(), &camel));
    for cwd in [json!(null), json!("src"), json!("/no/such/SECRET")] {
        refused(yard, &but(hook, "cwd", cwd));
    }
}

#[test]
fn every_hook_is_held_to_the_checks_of_a_start_before_anything_is_read_or_written() {
    untouched(|yard| {
        for client in CLIENTS {
            let edit = Tool::Replaces("src/a.rs");
            for hook in [
                client.begins(yard, "s2", "one", edit),
                client.ran(yard, "s2", ("one", edit), &json!({})),
                client.failed(yard, "s2", "one", edit),
                client.stop(yard, "s2"),
                client.session_end(yard, "s2"),
            ] {
                names_no_caller(yard, &hook);
                let beside = yard.scratch.home().canonicalize().unwrap();
                let beside = [(PROJECT_DIR, beside.to_str().unwrap())];
                assert_refused(&run_under(yard, &hook, &beside), "another project's");
            }
        }
    });
}

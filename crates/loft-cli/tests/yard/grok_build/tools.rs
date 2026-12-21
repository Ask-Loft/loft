//! What each client's tool calls are read as: the shell command, edit or read each tool is, where
//! it runs, and what a call that says two things, or leaves something out, comes to.

use serde_json::{Value, json};

use super::native::{BOTH, Client, Tool, merged};
use super::{open, piped, queued, refused, reply, root, untouched, with};
use crate::common::yard::{Yard, document};
use crate::common::{stderr, stdout};

/// Starts `session` of `client`, by which the Agents Window tells its main agent.
fn started(yard: &Yard, client: Client, session: &str) {
    reply(yard, &client.start(yard, session));
}

/// What the start of each call in `hooks` consults, once each was let go on.
fn consulted(yard: &Yard, client: Client, hooks: &[Value]) -> Vec<Value> {
    for hook in hooks {
        assert_eq!(reply(yard, hook), client.allowed(), "{hook}");
    }
    let events = queued(yard, client.host(), "s2");
    let starts = events.iter().filter(|event| event["kind"] == "tool.start");
    starts
        .map(|start| json!([start["tool"], start["loft"], start["reads"], start["edits"]]))
        .collect()
}

#[test]
fn each_client_s_tools_are_the_shell_command_edit_or_read_they_stand_for() {
    let names = [
        ["Shell", "Write", "StrReplace", "Delete", "Read"],
        [
            "run_terminal_command",
            "write",
            "search_replace",
            "Delete",
            "read_file",
        ],
    ];
    for (client, [shell, write, replace, delete, read]) in BOTH.into_iter().zip(names) {
        let yard = open();
        started(&yard, client, "s2");
        let absolute = format!("{}/src/lib.rs", root(&yard));
        let calls = [
            Tool::Runs("loft check && cat spec/a.yaml"),
            Tool::Writes("spec/a.yaml"),
            Tool::Replaces("spec/b.yaml"),
            Tool::Deletes("spec/c.yaml"),
            Tool::Reads("spec/a.yaml"),
            Tool::Reads(&absolute),
        ];
        let hooks: Vec<Value> = (calls.iter().enumerate())
            .map(|(at, tool)| client.begins(&yard, "s2", &format!("call-{at}"), *tool))
            .collect();
        let spec = json!(["spec"]);
        assert_eq!(
            consulted(&yard, client, &hooks),
            [
                json!([shell, ["check"], spec, null]),
                json!([write, null, null, spec]),
                json!([replace, null, null, spec]),
                json!([delete, null, null, spec]),
                json!([read, null, spec, null]),
                json!([read, null, ["code"], null]),
            ],
            "{client:?}"
        );
    }
}

/// `hook`'s input with `more` in it, under each name the client gives the input.
fn given(mut hook: Value, more: &Value) -> Value {
    for field in ["tool_input", "toolInput"] {
        if hook[field].is_object() {
            hook[field] = merged(hook[field].clone(), more);
        }
    }
    hook
}

#[test]
fn a_call_whose_aliases_disagree_is_refused_before_anything_changes() {
    untouched(|yard| {
        for client in BOTH {
            let write = client.begins(yard, "s2", "call", Tool::Writes("src/a.rs"));
            let runs = client.begins(yard, "s2", "call", Tool::Runs("true"));
            let conflicts = [
                json!({"tool_name": "Shell", "toolName": "Write"}),
                json!({"tool_name": "Write", "toolName": null}),
                json!({"tool_use_id": "call", "toolUseId": "SECRET"}),
                json!({"tool_input": {"file_path": "a"}, "toolInput": {"file_path": "SECRET"}}),
                json!({"tool_input": {"file_path": "a"}, "toolInput": "SECRET"}),
            ];
            for conflict in conflicts {
                refused(yard, &merged(write.clone(), &conflict));
            }
            for path in [json!("spec/SECRET"), json!(3), json!(null)] {
                refused(yard, &given(write.clone(), &json!({ "path": path })));
            }
            for conflict in [
                json!({"cwd": "/SECRET", "working_directory": "/tmp"}),
                json!({"cwd": "/tmp", "working_directory": "SECRET"}),
                json!({"cwd": 3, "working_directory": "/tmp"}),
            ] {
                refused(yard, &given(runs.clone(), &conflict));
            }
            // The directory beside the input is another word for the input's own.
            let beside = merged(runs.clone(), &json!({ "cwd": root(yard) }));
            refused(yard, &given(beside, &json!({"working_directory": "/tmp"})));
            // Each of the two events a call ends by is held to the same.
            for failed in [false, true] {
                let ends = client.ends(yard, "s2", "call", Tool::Writes("a"), failed);
                refused(yard, &merged(ends, &json!({"toolUseId": "another"})));
            }
            // A name or an id that is none of its kind says nothing certain either.
            for (field, alias, wrong) in [
                ("tool_name", "toolName", json!(3)),
                ("tool_use_id", "toolUseId", json!(["call"])),
            ] {
                let only = with(write.clone(), &[(alias, None), (field, Some(wrong))]);
                refused(yard, &only);
            }
        }
    });
}

/// Asserts that the raw `hook` is refused for a field given twice, in words that hold none of it.
fn repeats_a_field(yard: &Yard, hook: &str) {
    let native = piped(yard, hook.as_bytes(), &[]);
    assert_eq!(native.status.code(), Some(1), "{hook}: {}", stdout(&native));
    assert_eq!(stdout(&native), "", "{hook}");
    assert_eq!(stderr(&native), "the hook gives a field twice\n", "{hook}");
    let output = piped(yard, hook.as_bytes(), &["--format", "json"]);
    let document = document("hook", &output);
    assert_eq!(document["outcome"], "error", "{hook}");
    assert!(!document.to_string().contains("SECRET"), "{document}");
}

#[test]
fn a_field_repeated_within_a_tool_s_input_is_refused_before_a_judgment_however_it_is_spelled() {
    const PATH: &str = r#""file_path":"spec/a.yaml""#;
    // A reader that kept the last of two would judge another file than the client may edit.
    let repeated = [
        format!(r#"{PATH},"file_path":"src/SECRET.rs""#),
        format!("{PATH},{PATH}"),
        format!(r#"{PATH},"file\u005fpath":"src/SECRET.rs""#),
        format!(r#""\u0066ile_path":"src/SECRET.rs",{PATH}"#),
        format!(r#"{PATH},"edits":[{{"old":"a"}},{{"old":"SECRET","\u006fld":"b"}}]"#),
        format!(r#"{PATH},"a":{{"b":{{"c":1,"d":[[{{"e":1,"e":1}}]]}}}}"#),
    ];
    untouched(|yard| {
        for client in BOTH {
            let write = client.begins(yard, "s2", "call", Tool::Writes("spec/a.yaml"));
            let write = write.to_string();
            assert!(write.contains(PATH), "{write}");
            // Under the first of the names the client gives its input, then under each.
            let first = repeated.iter().map(|input| write.replacen(PATH, input, 1));
            let each = repeated.iter().map(|input| write.replace(PATH, input));
            for hook in first.chain(each) {
                repeats_a_field(yard, &hook);
            }
        }
    });
}

#[test]
fn one_name_in_two_objects_is_no_repetition_and_an_input_nested_past_reading_is_refused() {
    for client in BOTH {
        let yard = open();
        started(&yard, client, "s2");
        let write = client.begins(&yard, "s2", "call", Tool::Writes("spec/a.yaml"));
        let edits = json!({"edits": [{"old": "a", "n": -1}, {"old": "b", "n": 1.5}],
            "old": {"old": null, "all": true}});
        let seen = consulted(&yard, client, &[given(write.clone(), &edits)]);
        assert_eq!(seen[0][3], json!(["spec"]), "{client:?}");
        let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
        let deep = write.to_string().replace(r#""spec/a.yaml""#, &deep);
        let output = piped(&yard, deep.as_bytes(), &[]);
        assert_eq!(output.status.code(), Some(1), "{client:?}");
        let unreadable = "the hook is no JSON object that can be read\n";
        assert_eq!(stderr(&output), unreadable, "{client:?}");
    }
}

#[test]
fn aliases_that_agree_are_one_call() {
    for client in BOTH {
        let yard = open();
        started(&yard, client, "s2");
        let whole = format!("{}/spec/a.yaml", root(&yard));
        let write = client.begins(&yard, "s2", "one", Tool::Writes("spec/a.yaml"));
        let same = given(write, &json!({ "path": whole }));
        let runs = client.begins(&yard, "s2", "two", Tool::Runs("cat a.yaml"));
        let below = format!("{}/spec", root(&yard));
        let runs = given(runs, &json!({"cwd": below, "working_directory": below}));
        let runs = merged(runs, &json!({ "cwd": below }));
        std::fs::create_dir(yard.scratch.0.join("spec")).unwrap();
        let seen = consulted(&yard, client, &[same, runs]);
        assert_eq!(seen[0][3], json!(["spec"]), "{client:?}");
        assert_eq!(seen[1][2], json!(["spec"]), "{client:?}");
    }
}

#[test]
fn a_call_whose_input_is_missing_or_cut_short_names_no_path_and_no_command() {
    for client in BOTH {
        let yard = open();
        started(&yard, client, "s2");
        let without = |field: &str, input: Value| {
            let tool = if field == "command" {
                Tool::Runs("cat spec/a.yaml")
            } else {
                Tool::Writes("spec/a.yaml")
            };
            let mut hook = client.begins(&yard, "s2", field, tool);
            hook["tool_input"] = input.clone();
            if client == Client::Terminal {
                hook["toolInput"] = input;
            }
            hook
        };
        let cut = merged(
            without("cut", json!({"file_path": "spec/a [truncated]"})),
            &json!({"toolInputTruncated": true}),
        );
        let none = without("none", json!(null));
        let none = with(none, &[("tool_input", None), ("toolInput", None)]);
        let hooks = [
            without("file_path", json!({})),
            without("file_path", json!({"file_path": ""})),
            without("file_path", json!({"file_path": 3})),
            without("file_path", json!("spec/a.yaml [truncated]")),
            without("command", json!({"description": "cat spec/a.yaml"})),
            without("command", json!({"command": ["cat", "spec/a.yaml"]})),
            cut,
            none,
        ];
        for seen in consulted(&yard, client, &hooks) {
            assert_eq!(
                seen.as_array().unwrap()[1..],
                [json!(null), json!(null), json!(null)]
            );
        }
        // A cut input still tells what it holds whole.
        let whole = client.begins(&yard, "s2", "whole", Tool::Writes("spec/a.yaml"));
        let whole = merged(whole, &json!({"toolInputTruncated": true}));
        assert_eq!(
            consulted(&yard, client, &[whole]).last().unwrap()[3],
            json!(["spec"])
        );
    }
}

/// `client`'s shell call of `line` in the directory `dir`, as the client tells of it.
fn runs_in(yard: &Yard, client: Client, call: &str, line: &str, dir: &str) -> Value {
    let hook = client.begins(yard, "s2", call, Tool::Runs(line));
    let hook = merged(hook, &json!({ "cwd": dir }));
    match client {
        Client::Window => given(hook, &json!({ "cwd": dir })),
        Client::Terminal => hook,
    }
}

#[test]
fn a_command_is_read_from_the_directory_it_runs_in_and_kept_as_the_session_s_own() {
    let outside = crate::common::Scratch::empty();
    let outside = outside.0.canonicalize().unwrap().display().to_string();
    for client in BOTH {
        let yard = open();
        for dir in ["spec", "src"] {
            std::fs::create_dir(yard.scratch.0.join(dir)).unwrap();
        }
        started(&yard, client, "s2");
        let below = |dir: &str| format!("{}/{dir}", root(&yard));
        let hooks = [
            runs_in(&yard, client, "one", "cat a.yaml", &below("spec")),
            runs_in(&yard, client, "two", "cat a.yaml", &outside),
            runs_in(&yard, client, "three", "cat ../spec/a.yaml", &below("src")),
            runs_in(&yard, client, "four", "cat spec/a.yaml", &root(&yard)),
            runs_in(&yard, client, "five", "cat spec/a.yaml", &below("gone")),
        ];
        let seen = consulted(&yard, client, &hooks);
        let reads: Vec<&Value> = seen.iter().map(|start| &start[2]).collect();
        assert_eq!(reads[0], &json!(["spec"]), "{client:?}");
        assert_eq!(reads[1], &json!(["other"]), "{client:?}");
        assert_eq!(reads[2], &json!(["spec"]), "{client:?}");
        assert_eq!(reads[3], &json!(["spec"]), "{client:?}");
        for event in queued(&yard, client.host(), "s2") {
            assert_eq!(event["dir"], root(&yard), "{client:?}");
        }
    }
}

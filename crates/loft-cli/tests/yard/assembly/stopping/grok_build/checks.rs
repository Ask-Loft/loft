//! The runs of an Assembly's declared checks in either client's shell calls: one starts once
//! nothing refuses its call, and ends only as the client supplies the exit code of that very call.
//! Whatever else the client says of the call, or leaves out, the run has no end and never passes.

use std::time::Duration;

use serde_json::{Value, json};

use crate::common::snapshot::snapshot;
use crate::common::yard::{EPOCH_TEXT, Yard, block};
use crate::yard::assembly::{CHECK, building};
use crate::yard::grok_build::native::{BOTH, Client, Tool, merged};
use crate::yard::grok_build::{
    CODE, SECRET, SPEC, begun, queued, reply, stopped, together_beside_a_write, with,
};

/// An Assembly at Build, whose stage `build` `client`'s session `s2` works in and which declares
/// [`CHECK`], every session of it heard now.
fn checking(client: Client) -> Yard {
    let yard = building(Yard::with_spec());
    stopped(&yard);
    reply(&yard, &client.start(&yard, "s2"));
    let stage = json!([{"id": "build", "kind": "stage", "title": "build", "status": "active",
        "checks": [CHECK]}]);
    let written = yard.write("s2", &stage.to_string(), &["--host", client.host()]);
    assert_eq!(written["outcome"], "written", "{written}");
    let session = format!("{}~s2", client.host());
    yard.heard(&[(&session, EPOCH_TEXT), ("s1", EPOCH_TEXT)]);
    yard
}

/// Each run of the stage `build`, by how it stands and its exit code.
fn runs(yard: &Yard) -> Vec<(String, Value)> {
    let read = yard.read("s1", &[]);
    let runs = block(&read, "build")["runs"].as_array().cloned();
    let runs = runs.unwrap_or_default().into_iter();
    runs.map(|run| {
        assert_eq!(run["check"], CHECK, "{run}");
        (
            run["state"].as_str().unwrap().to_owned(),
            run["exit"].clone(),
        )
    })
    .collect()
}

fn state(state: &str, exit: Value) -> (String, Value) {
    (state.to_owned(), exit)
}

/// `hook`, the end of a call, whose results are `gave` in place of its own.
fn gave(hook: Value, gave: &Value) -> Value {
    let results = ["tool_output", "toolResult", "tool_response"];
    merged(with(hook, &results.map(|result| (result, None))), gave)
}

/// Makes `hook` one of a call that goes on in the background.
fn in_background(hook: &mut Value) {
    for input in ["tool_input", "toolInput"] {
        if hook[input].is_object() {
            hook[input]["is_background"] = json!(true);
        }
    }
}

/// `hook` with the names that `names` gives of its own fields.
fn renamed(mut hook: Value, names: &Value) -> Value {
    for (field, name) in names.as_object().unwrap() {
        if hook.get(field).is_some() {
            hook[field] = name.clone();
        }
    }
    hook
}

#[test]
fn a_run_starts_before_its_permitted_call_and_ends_with_the_exit_code_of_that_call() {
    for client in BOTH {
        let yard = checking(client);
        let line = format!("cd crates && {CHECK}");
        let runs_it = Tool::Runs(&line);
        reply(&yard, &client.begins(&yard, "s2", "one", runs_it));
        assert_eq!(runs(&yard), [state("running", Value::Null)], "{client:?}");
        // Told of again while it runs, the call starts no other run.
        reply(&yard, &client.begins(&yard, "s2", "one", runs_it));
        // The end of another call is not this one's.
        let other = client.ends(&yard, "s2", "other", Tool::Runs("ls"), false);
        reply(&yard, &other);
        assert_eq!(runs(&yard), [state("running", Value::Null)], "{client:?}");
        let ends = client.ends(&yard, "s2", "one", runs_it, false);
        for _ in 0..2 {
            reply(&yard, &ends);
            assert_eq!(runs(&yard), [state("passed", json!(0))], "{client:?}");
        }
        reply(&yard, &client.begins(&yard, "s2", "two", runs_it));
        let failed = match client {
            Client::Window => json!({"tool_output": json!({"exitCode": 101}).to_string()}),
            Client::Terminal => json!({"toolResult": {"exit_code": 101}}),
        };
        let ends = client.ends(&yard, "s2", "two", runs_it, false);
        reply(&yard, &gave(ends, &failed));
        assert_eq!(runs(&yard)[1], state("failed", json!(101)), "{client:?}");
    }
}

#[test]
fn a_call_told_of_twice_at_once_starts_one_run_which_its_end_settles() {
    for client in BOTH {
        let yard = checking(client);
        let begins = client.begins(&yard, "s2", "one", Tool::Runs(CHECK));
        // Both have read what the session keeps before either can write Yard Log.
        let (write, running) = together_beside_a_write(&yard, "feature", [&begins, &begins]);
        std::thread::sleep(Duration::from_secs(1));
        drop(write);
        for hook in running {
            let output = hook.wait_with_output().unwrap();
            assert!(output.status.success(), "{client:?}: {output:?}");
        }
        assert_eq!(runs(&yard), [state("running", Value::Null)], "{client:?}");
        let ends = client.ends(&yard, "s2", "one", Tool::Runs(CHECK), false);
        reply(&yard, &ends);
        assert_eq!(runs(&yard), [state("passed", json!(0))], "{client:?}");
    }
}

#[test]
fn an_exit_code_yard_log_cannot_take_yet_is_taken_as_the_turn_or_the_session_ends() {
    for client in BOTH {
        for session in [false, true] {
            let yard = checking(client);
            reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
            reply(&yard, &client.begins(&yard, "s2", "one", Tool::Runs(CHECK)));
            let folder = yard.folder("feature");
            let aside = yard.scratch.home().join("aside");
            std::fs::rename(&folder, &aside).unwrap();
            let ends = client.ends(&yard, "s2", "one", Tool::Runs(CHECK), false);
            reply(&yard, &ends);
            std::fs::rename(&aside, &folder).unwrap();
            assert_eq!(runs(&yard)[0].1, Value::Null, "{client:?}");
            let over = if session {
                client.session_end(&yard, "s2")
            } else {
                client.stop(&yard, "s2", "turn-one")
            };
            reply(&yard, &over);
            assert_eq!(runs(&yard)[0].1, 0, "{client:?}, the session: {session}");
        }
    }
}

#[test]
fn a_run_whose_call_ends_with_no_exit_code_never_passes() {
    for client in BOTH {
        let yard = checking(client);
        let runs_it = Tool::Runs(CHECK);
        let failed = match client {
            Client::Window => "postToolUseFailure",
            Client::Terminal => "post_tool_use_failure",
        };
        let failed = json!({"hook_event_name": failed, "hookEventName": failed});
        let text = json!({"output": "done"}).to_string();
        for (case, more) in [
            ("nothing", json!({})),
            (
                "prose",
                json!({"tool_output": SECRET, "toolResult": SECRET}),
            ),
            (
                "no code",
                json!({"tool_output": text, "tool_response": {"output": "done"}}),
            ),
            (
                "a word",
                json!({"tool_output": "{\"exitCode\": \"0\"}", "toolResult": {"exit_code": null}}),
            ),
            (
                "two codes",
                json!({"tool_output": "{\"exitCode\": 0}", "tool_response": {"exit_code": 1}}),
            ),
            (
                "two codes of one result",
                json!({"tool_output": "{\"exitCode\": 0, \"exit_code\": 1}",
                       "tool_response": {"exitCode": 0, "exit_code": 1}}),
            ),
            (
                "a code and a word",
                json!({"tool_output": "{\"exitCode\": 0, \"exit_code\": \"1\"}",
                       "tool_response": {"exitCode": 0, "exit_code": "1"}}),
            ),
            (
                "a result with a code beside one with two",
                json!({"tool_output": {"exitCode": 0},
                       "tool_response": {"exitCode": 1, "exit_code": 0}}),
            ),
            (
                "a failure that gives 0",
                json!({"tool_response": {"exitCode": 0}}),
            ),
            ("the background", json!({"tool_response": {"exitCode": 0}})),
        ] {
            let mut begins = client.begins(&yard, "s2", case, runs_it);
            let mut ends = gave(client.ends(&yard, "s2", case, runs_it, false), &more);
            if case == "the background" {
                in_background(&mut begins);
                in_background(&mut ends);
            }
            if case == "a failure that gives 0" {
                ends = renamed(ends, &failed);
            }
            if client == Client::Window {
                // Its own field alone is one that client sends.
                ends = with(ends, &[("toolResult", None)]);
            }
            reply(&yard, &begins);
            reply(&yard, &ends);
            let last = runs(&yard).pop().unwrap();
            assert_eq!(last, state("running", Value::Null), "{client:?}: {case}");
        }
        assert_eq!(runs(&yard).len(), 10, "{client:?}");
    }
}

#[test]
fn the_agents_window_supplies_no_exit_code_of_a_check_that_failed_so_its_run_has_no_end() {
    let client = Client::Window;
    let yard = checking(client);
    let runs_it = Tool::Runs(CHECK);
    reply(&yard, &client.begins(&yard, "s2", "one", runs_it));
    reply(&yard, &client.ends(&yard, "s2", "one", runs_it, true));
    assert_eq!(runs(&yard), [state("running", Value::Null)]);
    std::fs::remove_file(yard.scratch.home().join(".yard/sessions.json")).unwrap();
    assert_eq!(runs(&yard), [state("interrupted", Value::Null)]);
}

#[test]
fn a_refused_call_and_one_that_names_no_id_start_no_run() {
    for client in BOTH {
        let mut yard = checking(client);
        yard.git = (yard.git.clone().with_config("loft.guards", "enforce"))
            .with("M ", SPEC)
            .with("M ", CODE);
        let line = format!("git commit -m both && {CHECK}");
        let refused = client.begins(&yard, "s2", "one", Tool::Runs(&line));
        client.refusal(&reply(&yard, &refused));
        let another = format!(
            "loft yard task --release --host {} --session=s2 --agent a --agent-type b && {CHECK}",
            client.host()
        );
        let refused = client.begins(&yard, "s2", "two", Tool::Runs(&another));
        client.refusal(&reply(&yard, &refused));
        let unnamed = client.begins(&yard, "s2", "three", Tool::Runs(CHECK));
        let unnamed = merged(unnamed, &json!({"tool_use_id": "", "toolUseId": ""}));
        assert_eq!(reply(&yard, &unnamed), client.allowed());
        assert_eq!(runs(&yard), [], "{client:?}");
    }
}

#[test]
fn a_command_that_runs_no_declared_check_is_told_by_its_programs_alone_in_an_assembly_only() {
    for client in BOTH {
        let yard = checking(client);
        let line = format!("API_TOKEN={SECRET} make deploy | tee {SECRET}.txt");
        reply(&yard, &client.begins(&yard, "s2", "one", Tool::Runs(&line)));
        let events = queued(&yard, client.host(), "s2");
        let shell: Vec<&Value> = (events.iter())
            .filter(|event| event["kind"] == "shell")
            .collect();
        assert_eq!(shell.len(), 1, "{client:?}: {events:?}");
        assert_eq!(shell[0]["programs"], json!(["make", "tee"]));
        assert_eq!(shell[0]["host"], client.host());
        let text = snapshot(&yard.scratch.0.join(".yard"));
        let text: Vec<String> = (text.values())
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .collect();
        for kept in [format!("{events:?}"), text.concat()] {
            assert!(!kept.contains(SECRET) && !kept.contains("deploy"), "{kept}");
        }
        let plain = begun(client);
        reply(
            &plain,
            &client.begins(&plain, "s2", "one", Tool::Runs("make deploy")),
        );
        let events = queued(&plain, client.host(), "s2");
        assert!(
            events.iter().all(|event| event["kind"] != "shell"),
            "{events:?}"
        );
    }
}

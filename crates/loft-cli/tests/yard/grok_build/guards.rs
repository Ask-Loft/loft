//! The guards over each client's tool calls: a refusal in that client's own words, which neither
//! an unwritable state nor an unreachable page server turns into permission, a breach let through
//! and kept, and what a guard remembers of a session whose activity still waits to be delivered.

use std::fs;
use std::net::TcpListener;
use std::time::{Duration, Instant};

use loft_ports::lock;
use serde_json::{Value, json};

use super::native::{BOTH, Client, Tool, merged};
use super::{queued, reply, state_path, stopped, told};
use crate::common::yard::{ASK, Yard, document, name_server};

const SPEC: &str = "spec/shelf.yaml";
const CODE: &str = "src/lib.rs";
const COMMIT: &str = "git commit -m both";

/// A repository at the guards' `level` whose next commit holds `spec/` and code, with the working
/// stage of `client`'s session `s2`, which has started.
fn guarded(client: Client, level: &str) -> Yard {
    let mut yard = Yard::new();
    yard.git = yard
        .git
        .with_config("loft.guards", level)
        .with("M ", SPEC)
        .with("M ", CODE);
    yard.write("s2", ASK, &["--host", client.host()]);
    stopped(&yard);
    reply(&yard, &client.start(&yard, "s2"));
    yard
}

/// The rule and the response of each breach `client`'s session `s2` keeps.
fn breaches(yard: &Yard, client: Client) -> Vec<(String, String)> {
    let events = queued(yard, client.host(), "s2");
    let breaches = events.iter().filter(|event| event["kind"] == "guard");
    let text = |event: &Value, field: &str| event[field].as_str().unwrap().to_owned();
    breaches
        .map(|event| (text(event, "rule"), text(event, "response")))
        .collect()
}

#[test]
fn a_refused_call_is_denied_in_the_client_s_own_words_with_the_reason() {
    for client in BOTH {
        let yard = guarded(client, "enforce");
        let begins = |call, tool| reply(&yard, &client.begins(&yard, "s2", call, tool));
        let commit = client.refusal(&begins("one", Tool::Runs(COMMIT)));
        assert!(commit.contains("spec-and-code-in-one-commit"), "{commit}");
        assert_eq!(begins("two", Tool::Writes(SPEC)), client.allowed());
        for (call, tool) in [
            ("three", Tool::Writes(CODE)),
            ("four", Tool::Replaces(CODE)),
            ("five", Tool::Deletes(CODE)),
        ] {
            let edit = client.refusal(&begins(call, tool));
            assert!(edit.contains("code-in-spec"), "{edit}");
        }
        // Neither a read nor another command is an edit.
        assert_eq!(begins("six", Tool::Reads(CODE)), client.allowed());
        assert_eq!(begins("seven", Tool::Runs("ls src")), client.allowed());
    }
}

#[test]
fn a_breach_the_level_lets_through_is_allowed_and_its_rule_kept() {
    for client in BOTH {
        for (level, response) in [("warn", "told"), ("record", "recorded")] {
            let yard = guarded(client, level);
            let hooks = [
                client.begins(&yard, "s2", "one", Tool::Runs(COMMIT)),
                client.begins(&yard, "s2", "two", Tool::Writes(SPEC)),
                client.begins(&yard, "s2", "three", Tool::Writes(CODE)),
            ];
            for hook in &hooks {
                assert_eq!(reply(&yard, hook), client.allowed(), "{client:?} {level}");
            }
            let kept = ["spec-and-code-in-one-commit", "code-in-spec"];
            let kept = kept.map(|rule| (rule.to_owned(), response.to_owned()));
            assert_eq!(breaches(&yard, client), kept, "{client:?}");
            assert_eq!(
                told(&queued(&yard, client.host(), "s2")),
                [
                    "tool.start one",
                    "guard",
                    "tool.start two",
                    "tool.start three",
                    "guard"
                ],
                "a call that goes on has not ended"
            );
        }
    }
}

#[test]
fn a_call_that_names_no_id_is_held_to_the_guards_all_the_same() {
    for client in BOTH {
        let yard = guarded(client, "enforce");
        let unnamed = |tool, id: Option<&str>| {
            let mut hook = client.begins(&yard, "s2", "call", tool);
            for name in ["tool_use_id", "toolUseId"] {
                hook.as_object_mut().unwrap().remove(name);
            }
            if let Some(id) = id {
                hook["tool_use_id"] = json!(id);
            }
            reply(&yard, &hook)
        };
        client.refusal(&unnamed(Tool::Runs(COMMIT), None));
        client.refusal(&unnamed(Tool::Runs(COMMIT), Some(" ")));
        reply(
            &yard,
            &client.begins(&yard, "s2", "spec", Tool::Writes(SPEC)),
        );
        client.refusal(&unnamed(Tool::Writes(CODE), None));
        assert_eq!(breaches(&yard, client).len(), 3, "{client:?}");
        // A call that cannot be told from another is no activity.
        assert_eq!(
            told(&queued(&yard, client.host(), "s2")),
            ["guard", "guard", "tool.start spec", "guard"]
        );
    }
}

#[test]
fn a_call_whose_input_is_cut_is_judged_by_what_it_holds_whole_and_by_nothing_made_up() {
    for client in BOTH {
        let yard = guarded(client, "enforce");
        let cut = json!({"toolInputTruncated": true});
        let runs = client.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
        client.refusal(&reply(&yard, &merged(runs, &cut)));
        reply(
            &yard,
            &client.begins(&yard, "s2", "two", Tool::Writes(SPEC)),
        );
        let edit = client.begins(&yard, "s2", "three", Tool::Writes("src/lib [truncated]"));
        assert_eq!(reply(&yard, &merged(edit, &cut)), client.allowed());
    }
}

#[test]
fn a_refusal_stands_where_the_session_s_state_cannot_be_saved() {
    for client in BOTH {
        let yard = guarded(client, "enforce");
        reply(
            &yard,
            &client.begins(&yard, "s2", "one", Tool::Writes(SPEC)),
        );
        let state = state_path(&yard, client.host(), "s2");
        let before = fs::read(&state).unwrap();
        // A directory in its lock's place: the state can be read, and never locked or written.
        let lock = state.with_extension("lock");
        fs::remove_file(&lock).unwrap();
        fs::create_dir(&lock).unwrap();
        for (call, tool) in [("two", Tool::Runs(COMMIT)), ("three", Tool::Writes(CODE))] {
            client.refusal(&reply(&yard, &client.begins(&yard, "s2", call, tool)));
        }
        assert_eq!(fs::read(&state).unwrap(), before);
    }
}

#[test]
fn a_terminal_ui_refusal_stands_where_nothing_of_the_session_can_be_kept_or_read() {
    let client = Client::Terminal;
    let yard = guarded(client, "enforce");
    let state = state_path(&yard, client.host(), "s2");
    let sessions = state.parent().unwrap().parent().unwrap();
    let _ = fs::remove_dir_all(sessions);
    fs::write(sessions, "no directory").unwrap();
    let commit = client.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
    client.refusal(&reply(&yard, &commit));
    // State that reads as none is left as it is, and stands in no refusal's way.
    fs::remove_file(sessions).unwrap();
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(&state, "{broken").unwrap();
    client.refusal(&reply(&yard, &commit));
    assert_eq!(fs::read_to_string(&state).unwrap(), "{broken");
}

#[test]
fn a_page_server_that_never_answers_holds_back_no_refusal_for_long() {
    for client in BOTH {
        let yard = guarded(client, "enforce");
        // It takes the connection and says nothing.
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        name_server(&yard, silent.local_addr().unwrap().port());
        let home = yard.scratch.home().join(".yard");
        let mut server = yard.home_file("server.json");
        server["instance"] = json!("an-instance");
        fs::write(home.join("server.json"), server.to_string()).unwrap();
        fs::write(home.join("token"), "a-token").unwrap();
        let held = lock::lock(&home.join("server.lock")).unwrap();
        let began = Instant::now();
        let commit = client.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
        client.refusal(&reply(&yard, &commit));
        // The Terminal UI ends a permission hook after 5 seconds and lets the call go on.
        assert!(began.elapsed() < Duration::from_secs(4), "{client:?}");
        // Nor do other hooks of the session that hold its state and its way to the server.
        let state = state_path(&yard, client.host(), "s2");
        let busy = ["state.lock", "posting.lock"];
        let busy = busy.map(|name| lock::lock(&state.with_file_name(name)).unwrap());
        let began = Instant::now();
        client.refusal(&reply(&yard, &commit));
        assert!(began.elapsed() < Duration::from_secs(4), "{client:?}");
        drop((held, busy));
        assert_ne!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

#[test]
fn an_edit_under_spec_that_waits_to_be_delivered_also_holds_the_session_s_own_yard_writes() {
    const STAGE: &str = r#"[{"id": "next", "kind": "stage", "title": "Next", "status": "active"}]"#;
    for client in BOTH {
        let yard = guarded(client, "enforce");
        let host = client.host();
        let write = |session| {
            let args = ["write", "--host", host, "--session", session];
            document("write", &yard.run_with(&args, STAGE))
        };
        reply(
            &yard,
            &client.begins(&yard, "s2", "one", Tool::Writes(SPEC)),
        );
        let refused = write("s2");
        assert_eq!(refused["outcome"], "refused", "{client:?}: {refused}");
        assert_eq!(refused["errors"][0]["kind"], "guard", "{refused}");
        // Another session of the same host edited nothing.
        assert_ne!(write("s3")["errors"][0]["kind"], "guard", "{client:?}");
    }
}

#[test]
fn a_tool_that_works_outside_the_workspace_is_not_judged_as_the_session_s_own_files() {
    let outside = crate::common::Scratch::empty();
    let outside = outside.0.canonicalize().unwrap();
    for client in BOTH {
        let yard = guarded(client, "enforce");
        let begins = |call, tool| client.begins(&yard, "s2", call, tool);
        reply(&yard, &begins("one", Tool::Writes(SPEC)));
        // The one relative path is the workspace's file, or not, by where the tool runs.
        let there = merged(
            begins("two", Tool::Writes(CODE)),
            &json!({ "cwd": outside }),
        );
        assert_eq!(reply(&yard, &there), client.allowed(), "{client:?}");
        client.refusal(&reply(&yard, &begins("three", Tool::Writes(CODE))));
        let events = queued(&yard, client.host(), "s2");
        let dirs: Vec<&Value> = events.iter().map(|event| &event["dir"]).collect();
        assert!(
            dirs.iter().all(|dir| **dir == super::root(&yard)),
            "{dirs:?}"
        );
        assert_eq!(told(&events)[1], "tool.start two");
        assert_eq!(events[1]["edits"], json!(["other"]), "{}", events[1]);
    }
}

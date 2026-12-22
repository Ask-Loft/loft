//! What a session of each client leaves of its activity: its turns and tool calls, and nothing of
//! an agent that is not beyond doubt the session's main one.

use std::collections::BTreeMap;
use std::fs;

use serde_json::{Value, json};

use super::native::{BOTH, Client, INTERRUPTED, Tool, merged};
use super::{SECRET, kept, open, queued, reply, root, state, told, turns};
use crate::common::served::Served;
use crate::common::yard::events::posted_log;
use crate::common::yard::{ASK, Yard};

const CODE: &str = "src/lib.rs";
const COMMIT: &str = "git commit -m both";

/// The key of `session` of `client` in the machine's files.
pub fn key(client: Client, session: &str) -> String {
    format!("{}~{session}", client.host())
}

pub fn log(yard: &Yard, client: Client) -> Vec<Value> {
    posted_log(yard, &key(client, "s2"))
}

/// A repository with Yard Log open and a page server running.
pub fn served() -> (Yard, Served) {
    let yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let served = Served::start(&yard, &[]);
    (yard, served)
}

pub fn all(yard: &Yard, hooks: &[Value]) {
    for hook in hooks {
        reply(yard, hook);
    }
}

#[test]
fn a_prompt_starts_a_turn_and_a_stop_ends_it_with_the_calls_between_them() {
    for client in BOTH {
        let (yard, _served) = served();
        let runs = Tool::Runs("cat src/lib.rs");
        let fails = Tool::Runs("false");
        let edits = Tool::Writes(CODE);
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                client.prompt(&yard, "s2", "turn-one"),
                client.begins(&yard, "s2", "one", runs),
                client.ends(&yard, "s2", "one", runs, false),
                client.begins(&yard, "s2", "two", fails),
                client.ends(&yard, "s2", "two", fails, true),
                client.begins(&yard, "s2", "three", edits),
                client.ends(&yard, "s2", "three", edits, true),
                client.stop(&yard, "s2", "turn-one"),
            ],
        );
        let events = log(&yard, client);
        assert_eq!(
            told(&events),
            [
                "turn.start",
                "tool.start one",
                "tool.end one",
                "tool.start two",
                "tool.end two",
                "tool.start three",
                // The first edit of code with no approved plan is told of, once.
                "guard",
                "tool.end three",
                "turn.end"
            ],
            "{client:?}"
        );
        for event in events.iter().filter(|event| event["kind"] != "guard") {
            assert_eq!(event["turn"], "turn-one", "{event}");
            assert_eq!(event["host"], client.host(), "{event}");
            assert_eq!(event["session"], "s2", "{event}");
            assert!(event["agent"].is_null(), "{event}");
        }
        let failed: Vec<&Value> = [2, 4, 7].iter().map(|at| &events[*at]["failed"]).collect();
        assert_eq!(failed, [&json!(false), &json!(true), &json!(true)]);
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
        for files in kept(&yard) {
            for (path, bytes) in files {
                let text = String::from_utf8_lossy(&bytes);
                assert!(!text.contains(SECRET), "{path}");
            }
        }
    }
}

#[test]
fn the_first_event_and_each_turn_s_start_declare_only_what_the_client_supports() {
    for client in BOTH {
        let yard = open();
        let read = Tool::Reads(CODE);
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                // A conversation may be heard first in the middle of a turn.
                client.begins(&yard, "s2", "one", read),
                client.ends(&yard, "s2", "one", read, false),
                client.prompt(&yard, "s2", "turn-two"),
                client.stop(&yard, "s2", "turn-two"),
                client.prompt(&yard, "s2", "turn-three"),
            ],
        );
        let events = queued(&yard, client.host(), "s2");
        let described = events.iter().map(|event| event["adapter"].is_object());
        assert_eq!(
            described.collect::<Vec<_>>(),
            [true, false, true, false, true]
        );
        for event in [&events[0], &events[2], &events[4]] {
            assert_eq!(
                event["adapter"]["capabilities"],
                json!({"events": ["turn.start", "turn.end", "tool.start", "tool.end"], "usage": [],
                    "nativeQuestions": false, "nativePlans": false, "taskMirroring": false,
                    "consults": true})
            );
        }
        for event in &events {
            for absent in ["tokens", "model", "usageSource"] {
                assert!(event.get(absent).is_none(), "{event}");
            }
        }
    }
}

/// `yard` with a next commit that holds `spec/` and code, which a guard refuses.
fn refusing(mut yard: Yard) -> Yard {
    yard.git = yard.git.with("M ", "spec/shelf.yaml").with("M ", CODE);
    yard
}

#[test]
fn a_denied_call_ends_as_failed_once_whether_or_not_the_client_tells_of_it_again() {
    for client in BOTH {
        let yard = refusing(open());
        reply(&yard, &client.start(&yard, "s2"));
        let commit = client.begins(&yard, "s2", "one", Tool::Runs(COMMIT));
        client.refusal(&reply(&yard, &commit));
        let denied = ["tool.start one", "guard", "tool.end one"];
        let events = queued(&yard, client.host(), "s2");
        let kinds = told(&events);
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        for kind in denied {
            assert!(kinds.contains(&kind.to_owned()), "{kinds:?}");
        }
        let end = events.iter().find(|event| event["kind"] == "tool.end");
        assert_eq!(end.unwrap()["failed"], true);
        // The Agents Window may still tell of the call as one that failed, and either client's
        // hook may run again for it: the refusal stands, and is one refusal.
        let denied = json!({"failure_type": "permission_denied"});
        for failed in [true, false] {
            let end = client.ends(&yard, "s2", "one", Tool::Runs(COMMIT), failed);
            reply(&yard, &merged(end, &denied));
        }
        client.refusal(&reply(&yard, &commit));
        assert_eq!(queued(&yard, client.host(), "s2"), events, "{client:?}");
        // The same id given to a call that goes on is a call again.
        let runs = Tool::Runs("ls");
        reply(&yard, &client.begins(&yard, "s2", "one", runs));
        reply(&yard, &client.ends(&yard, "s2", "one", runs, false));
        let after = told(&queued(&yard, client.host(), "s2"));
        assert_eq!(after[3..], ["tool.start one", "tool.end one"]);
    }
}

#[test]
fn a_session_s_end_ends_its_turn_and_a_later_stop_begins_or_ends_nothing() {
    for client in BOTH {
        let yard = open();
        let mut teardown = client.stop(&yard, "s2", "turn-one");
        teardown.as_object_mut().unwrap().remove(client.turn());
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                client.prompt(&yard, "s2", "turn-one"),
                client.begins(&yard, "s2", "one", Tool::Reads(CODE)),
                client.session_end(&yard, "s2"),
                teardown.clone(),
                client.stop(&yard, "s2", "turn-one"),
                client.session_end(&yard, "s2"),
            ],
        );
        let whole = ["turn.start", "tool.start one", "turn.end"];
        assert_eq!(told(&queued(&yard, client.host(), "s2")), whole);
        // A session of another id, and the same id in the other client, begin with nothing.
        let other = BOTH.into_iter().find(|other| *other != client).unwrap();
        for (client, session) in [(client, "s3"), (other, "s2")] {
            reply(&yard, &client.start(&yard, session));
            reply(
                &yard,
                &client.begins(&yard, session, "one", Tool::Reads(CODE)),
            );
            let events = queued(&yard, client.host(), session);
            assert_eq!(told(&events), ["tool.start one"], "{client:?} {session}");
            assert_eq!(events[0]["session"], session);
            assert_eq!(events[0]["host"], client.host());
        }
        assert_eq!(told(&queued(&yard, client.host(), "s2")), whole);
    }
}

#[test]
fn a_stop_that_comes_late_or_twice_leaves_the_turn_under_way_alone() {
    for client in BOTH {
        let yard = open();
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                client.prompt(&yard, "s2", "turn-one"),
                client.stop(&yard, "s2", "turn-one"),
                client.stop(&yard, "s2", "turn-one"),
                client.prompt(&yard, "s2", "turn-two"),
                client.stop(&yard, "s2", "turn-one"),
                merged(
                    client.begins(&yard, "s2", "one", Tool::Reads(CODE)),
                    &json!({"generation_id": ""}),
                ),
                // The person's next prompt replaces a turn that no hook ends.
                client.prompt(&yard, "s2", "turn-three"),
                client.stop(&yard, "s2", "turn-two"),
                client.stop(&yard, "s2", "turn-three"),
            ],
        );
        assert_eq!(
            turns(&yard, client),
            [
                "turn.start turn-one",
                "turn.end turn-one",
                "turn.start turn-two",
                "tool.start turn-two",
                "turn.end turn-two",
                "turn.start turn-three",
                "turn.end turn-three"
            ],
            "{client:?}"
        );
    }
}

#[test]
fn a_terminal_ui_turn_that_fails_or_is_interrupted_ends_as_any_other_does() {
    let client = Client::Terminal;
    for name in ["stop_failure", INTERRUPTED] {
        let yard = open();
        let stop = client.stop(&yard, "s2", "turn-one");
        let event = [
            ("hookEventName", Some(json!(name))),
            ("hook_event_name", None),
        ];
        let stop = super::with(stop, &event);
        all(
            &yard,
            &[
                client.start(&yard, "s2"),
                client.prompt(&yard, "s2", "turn-one"),
                stop,
            ],
        );
        let events = queued(&yard, client.host(), "s2");
        assert_eq!(told(&events), ["turn.start", "turn.end"], "{name}");
    }
}

/// Everything a session does after its start, a commit the guards refuse a main agent among it.
fn work(client: Client, yard: &Yard) -> Vec<Value> {
    vec![
        client.prompt(yard, "s2", "turn-one"),
        client.begins(yard, "s2", "one", Tool::Runs(COMMIT)),
        client.ends(yard, "s2", "one", Tool::Runs(COMMIT), false),
        client.begins(yard, "s2", "two", Tool::Writes(CODE)),
        client.stop(yard, "s2", "turn-one"),
        client.session_end(yard, "s2"),
    ]
}

/// What `client` is answered where the hook has nothing to say.
fn passed(client: Client, hook: &Value) -> Value {
    match hook["hook_event_name"].as_str().unwrap() {
        "beforeSubmitPrompt" => json!({"continue": true}),
        "preToolUse" => client.allowed(),
        _ => json!({}),
    }
}

#[test]
fn an_agent_not_known_to_be_the_main_one_leaves_no_activity_and_is_not_judged() {
    let named = |field: &str| json!({ field: "another" });
    let others = [
        (Client::Window, "agent_id"),
        (Client::Window, "subagent_id"),
        (Client::Window, "parent_conversation_id"),
        (Client::Window, "parent_session_id"),
        (Client::Window, "parent_tool_call_id"),
        (Client::Terminal, "subagentType"),
        (Client::Terminal, "agent_type"),
        (Client::Terminal, "subagentId"),
        (Client::Terminal, "agent_id"),
        (Client::Terminal, "parentSessionId"),
    ];
    for (client, field) in others {
        let yard = refusing(open());
        reply(&yard, &client.start(&yard, "s2"));
        let before = kept(&yard);
        for hook in work(client, &yard) {
            let hook = merged(hook, &named(field));
            assert_eq!(reply(&yard, &hook), passed(client, &hook), "{field}");
        }
        assert_eq!(kept(&yard), before, "{field}");
        // The main agent of the same session is.
        client.refusal(&reply(&yard, &work(client, &yard)[1]));
    }
}

#[test]
fn an_agents_window_conversation_is_the_main_agent_s_only_by_its_own_start_in_that_workspace() {
    let client = Client::Window;
    let yard = refusing(open());
    let start = client.start(&yard, "s2");
    let nested = yard.scratch.0.join("nested");
    fs::create_dir(&nested).unwrap();
    let nested = json!({ "workspace_roots": [nested.canonicalize().unwrap()] });
    let commit = &work(client, &yard)[1];
    let let_go = |why: &str| {
        for hook in work(client, &yard) {
            assert_eq!(reply(&yard, &hook), passed(client, &hook), "{why}");
        }
        assert!(
            state(&yard, client.host(), "s2")["events"]
                .as_array()
                .is_none_or(Vec::is_empty)
        );
    };
    let_go("no start was heard");
    reply(
        &yard,
        &merged(start.clone(), &json!({"is_background_agent": true})),
    );
    let_go("a background agent's start");
    reply(&yard, &merged(start.clone(), &nested));
    let_go("a start in another workspace");
    reply(&yard, &client.start(&yard, "s3"));
    let_go("another conversation's start");
    reply(&yard, &Client::Terminal.start(&yard, "s2"));
    let_go("the other client's start");
    reply(&yard, &start);
    client.refusal(&reply(&yard, commit));
    // Several roots, or none, are no one workspace.
    for roots in [json!([]), json!([root(&yard), "/"])] {
        let hook = merged(commit.clone(), &json!({ "workspace_roots": roots }));
        assert_eq!(reply(&yard, &hook), client.allowed(), "{roots}");
    }
    // The same id started again in the background, or by no one certain, is the main agent's no
    // longer.
    let background = merged(start.clone(), &json!({"is_background_agent": true}));
    let unsaid = super::with(start.clone(), &[("is_background_agent", None)]);
    for again in [background, unsaid] {
        reply(&yard, &start);
        let events = queued(&yard, client.host(), "s2");
        assert_eq!(reply(&yard, &again), json!({}));
        assert_eq!(reply(&yard, commit), client.allowed(), "{again}");
        assert_eq!(queued(&yard, client.host(), "s2"), events);
    }
}

#[test]
fn a_whole_session_in_a_tree_that_does_not_use_loft_leaves_nothing_and_is_never_held_back() {
    for client in BOTH {
        let yard = refusing(Yard::new());
        let hooks = [vec![client.start(&yard, "s2")], work(client, &yard)].concat();
        for hook in hooks {
            assert_eq!(reply(&yard, &hook), passed(client, &hook), "{hook}");
        }
        assert!(kept(&yard).iter().all(BTreeMap::is_empty));
        assert!(!yard.scratch.home().join(".yard").exists());
    }
}

#[test]
fn a_conversation_whose_first_prompt_comes_before_its_start_is_guarded_from_its_start_on() {
    let client = Client::Window;
    let yard = refusing(open());
    // As a live window sends them. Nothing yet says whose the conversation is, so nothing is kept.
    let first = client.prompt(&yard, "s2", "turn-one");
    assert_eq!(reply(&yard, &first), passed(client, &first));
    assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    let told_of = super::context(&yard, &client.start(&yard, "s2"));
    assert!(told_of.contains("--session=s2"), "{told_of}");
    client.refusal(&reply(&yard, &work(client, &yard)[1]));
    all(
        &yard,
        &[
            client.stop(&yard, "s2", "turn-one"),
            client.prompt(&yard, "s2", "turn-two"),
            client.stop(&yard, "s2", "turn-two"),
        ],
    );
    let turns = super::turns(&yard, client);
    let bounds = turns.iter().filter(|turn| turn.starts_with("turn."));
    assert_eq!(
        bounds.collect::<Vec<_>>(),
        [
            "turn.end turn-one",
            "turn.start turn-two",
            "turn.end turn-two"
        ]
    );
}

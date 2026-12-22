//! A session of either client of Grok Build in which Yard Client waits: what its start is answered
//! and what is kept of it, that a prompt whose first line is `Use Yard` asks for Yard in that
//! session alone and makes no caller, and the sessions that need not ask.

use std::fs;

use serde_json::{Value, json};

use super::on_request;
use crate::common::served::{Served, free_port};
use crate::common::snapshot::snapshot;
use crate::common::stderr;
use crate::common::yard::{ASK, EPOCH_TEXT, Yard, name_server};
use crate::yard::assembly::started_with;
use crate::yard::grok_build::activity::log;
use crate::yard::grok_build::callers::recorded::taken;
use crate::yard::grok_build::delivery::Started;
use crate::yard::grok_build::native::{BOTH, Client, Tool, merged};
use crate::yard::grok_build::{
    CODE, SECRET, SPEC, WINDOW, context, queued, refusing, reply, state, stopped, told, with,
};

/// The caller the Agents Window's agent of session `s2` is told it is.
const CALLER: &str =
    "Yard caller: --host grok-build --session=s2. Use these arguments for Yard commands.";

/// The words of a prompt that asks, with more of it that nothing may keep.
const ASKING: &str = "Use Yard\nSECRET plan";

/// The prompt `words` of `client`'s session `session`, which starts the turn `turn`.
fn prompts(client: Client, yard: &Yard, session: &str, turn: &str, words: &str) -> Value {
    let hook = client.prompt(yard, session, turn);
    merged(hook, &json!({ "prompt": words }))
}

/// A repository in which Yard Client waits, whose person stopped the page server.
fn waiting(yard: Yard) -> Yard {
    let yard = on_request(yard);
    stopped(&yard);
    yard
}

/// The sessions kept as having asked.
fn asked(yard: &Yard) -> Value {
    let path = yard.scratch.home().join(".yard/asked.json");
    fs::read(path).map_or(Value::Null, |held| serde_json::from_slice(&held).unwrap())
}

#[test]
fn a_waiting_conversation_is_told_its_caller_and_how_the_person_asks_and_only_its_start_is_kept() {
    // A repository in which a briefing would have something to tell.
    let yard = Yard::with_spec();
    yard.write("s1", ASK, &[]);
    let yard = waiting(yard);
    let text = context(&yard, &Client::Window.start(&yard, "s2"));
    for said in [
        "Yard Client waits in this repository until the person asks for it",
        "a prompt whose first line is exactly `Use Yard`",
        "load the `yard` skill and read Yard Log as the caller below",
    ] {
        assert!(text.contains(said), "{said} in {text}");
    }
    assert!(text.ends_with(CALLER), "{text}");
    for untold in ["Yard Log is open", "revision", "Working tree"] {
        assert!(!text.contains(untold), "{untold} in {text}");
    }
    let kept = state(&yard, WINDOW, "s2");
    let told = kept.as_object().unwrap().iter();
    let empty = [json!(null), json!(false), json!(0), json!([]), json!({})];
    let told = told.filter(|(_, value)| !empty.contains(value));
    let mut told: Vec<&str> = told.map(|(field, _)| field.as_str()).collect();
    told.sort_unstable();
    assert_eq!(told, ["dir", "foreground", "waits"], "{kept}");
    // The evidence makes it a caller, as a start that is served does.
    assert!(taken(&yard, "s2"));
}

#[test]
fn a_waiting_start_of_the_terminal_ui_is_answered_with_nothing() {
    let yard = waiting(Yard::with_spec());
    let start = Client::Terminal.start(&yard, "s2");
    assert_eq!(reply(&yard, &start), json!({}));
}

#[test]
fn a_waiting_session_reads_nothing_starts_no_server_tells_of_no_activity_and_is_not_judged() {
    for client in BOTH {
        let yard = Yard::with_spec();
        yard.write("s1", ASK, &[]);
        let mut yard = on_request(refusing(yard));
        yard.git = yard.git.with_config("loft.guards", "enforce");
        // One that is named would be heard, and would be started if it did not run.
        name_server(&yard, 7500);
        let read = || {
            let home = snapshot(&yard.scratch.home().join(".yard"));
            let own = format!("{}/s2/", client.host());
            let mut home: Vec<_> = home.into_iter().collect();
            home.retain(|(path, _)| !path.starts_with(&own));
            (home, snapshot(&yard.scratch.0.join(".yard")))
        };
        let before = read();
        let commit = Tool::Runs("git commit -m both");
        for hook in [
            client.start(&yard, "s2"),
            client.prompt(&yard, "s2", "turn-one"),
            client.begins(&yard, "s2", "one", commit),
            client.ends(&yard, "s2", "one", commit, false),
            client.begins(&yard, "s2", "two", Tool::Writes(CODE)),
            client.interrupted(&yard, "s2", "turn-one"),
            client.stop(&yard, "s2", "turn-one"),
            client.session_end(&yard, "s2"),
        ] {
            let reply = reply(&yard, &hook);
            assert_ne!(reply["permission"], "deny", "{hook}");
            assert_ne!(reply["decision"], "deny", "{hook}");
        }
        assert_eq!(read(), before, "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
        assert_eq!(asked(&yard), Value::Null, "{client:?}");
    }
}

#[test]
fn a_prompt_whose_first_line_is_exactly_the_words_asks_for_that_session_alone_and_is_not_saved() {
    for client in BOTH {
        for words in ["Use Yard", ASKING, "Use Yard\r\nSECRET plan"] {
            let yard = Yard::with_spec();
            yard.write("s1", ASK, &[]);
            let yard = waiting(refusing(yard));
            for session in ["s2", "s3"] {
                reply(&yard, &client.start(&yard, session));
            }
            reply(&yard, &prompts(client, &yard, "s2", "turn-one", words));
            let key = format!("{}~s2", client.host());
            assert_eq!(asked(&yard), json!({ key: EPOCH_TEXT }), "{words:?}");
            let commit = |session| {
                let commit = Tool::Runs("git commit -m both");
                reply(&yard, &client.begins(&yard, session, "one", commit))
            };
            client.refusal(&commit("s2"));
            assert_eq!(commit("s3"), client.allowed(), "{client:?} {words:?}");
            let events = queued(&yard, client.host(), "s2");
            assert_eq!(told(&events)[..2], ["turn.start", "tool.start one"]);
            assert_eq!(queued(&yard, client.host(), "s3"), Vec::<Value>::new());
            for (path, held) in snapshot(&yard.scratch.home().join(".yard")) {
                let held = String::from_utf8_lossy(&held).into_owned();
                assert!(!held.contains(SECRET), "{path}: {held}");
                assert!(!held.contains("Use Yard"), "{path}: {held}");
            }
        }
    }
}

#[test]
fn the_words_elsewhere_in_a_prompt_a_tool_and_the_skill_ask_for_nothing() {
    for client in BOTH {
        let yard = waiting(Yard::with_spec());
        reply(&yard, &client.start(&yard, "s2"));
        for words in [
            "",
            "Please Use Yard",
            "use yard",
            "Use Yard.",
            "Use Yard ",
            " Use Yard",
            "Use Yard for this",
            "\nUse Yard",
            "Plan the shelf.\nUse Yard",
            "/loft:yard",
            "$loft:yard",
        ] {
            reply(&yard, &prompts(client, &yard, "s2", "turn-one", words));
            assert_eq!(asked(&yard), Value::Null, "{client:?} {words:?}");
        }
        let unread = with(
            client.prompt(&yard, "s2", "turn-one"),
            &[("prompt", Some(json!(["Use Yard"])))],
        );
        reply(&yard, &unread);
        let skill = "plugins/loft/skills/yard/SKILL.md";
        for (call, tool) in [
            ("one", Tool::Runs("Use Yard")),
            ("two", Tool::Reads(skill)),
            ("three", Tool::Runs("echo 'Use Yard'")),
        ] {
            let hook = client.begins(&yard, "s2", call, tool);
            reply(&yard, &merged(hook, &json!({ "prompt": "Use Yard" })));
        }
        assert_eq!(asked(&yard), Value::Null, "{client:?}");
        assert_eq!(queued(&yard, client.host(), "s2"), Vec::<Value>::new());
    }
}

#[test]
fn a_prompt_of_another_agent_than_the_main_one_asks_for_nothing() {
    let cases = [
        (Client::Window, json!({"is_background_agent": true})),
        (Client::Window, json!({"subagent_id": "child"})),
        (Client::Window, json!({"parent_conversation_id": "s2"})),
        (Client::Terminal, json!({"subagentType": "explore"})),
    ];
    for (client, more) in cases {
        let yard = waiting(Yard::with_spec());
        reply(&yard, &client.start(&yard, "s2"));
        let hook = prompts(client, &yard, "s2", "turn-one", ASKING);
        reply(&yard, &merged(hook, &more));
        assert_eq!(asked(&yard), Value::Null, "{more}");
    }
}

#[test]
fn a_prompt_that_asks_before_the_conversation_starts_makes_no_caller_and_its_start_is_briefed() {
    let client = Client::Window;
    let yard = waiting(Yard::with_spec());
    let asking = prompts(client, &yard, "s2", "turn-one", ASKING);
    assert_eq!(reply(&yard, &asking), json!({"continue": true}));
    assert_eq!(asked(&yard), json!({"grok-build~s2": EPOCH_TEXT}));
    assert!(!taken(&yard, "s2"), "a prompt is no start");
    assert_eq!(state(&yard, WINDOW, "s2"), Value::Null);
    let text = context(&yard, &client.start(&yard, "s2"));
    assert!(text.contains("no Yard Log yet"), "{text}");
    assert!(!text.contains("waits in this repository"), "{text}");
    assert!(text.ends_with(CALLER), "{text}");
    assert!(taken(&yard, "s2"));
    // Its first prompt is the turn under way, told of again or not.
    reply(&yard, &asking);
    assert_eq!(told(&queued(&yard, WINDOW, "s2")), ["turn.start"]);
}

#[test]
fn a_prompt_that_asks_after_the_conversation_started_is_served_and_the_page_server_hears_of_it() {
    for client in BOTH {
        let yard = on_request(Yard::with_spec());
        yard.write("s1", ASK, &[]);
        let _served = Served::start(&yard, &[]);
        let key = format!("{}~s2", client.host());
        let heard = || {
            let sessions = yard.scratch.home().join(".yard/sessions.json");
            fs::read_to_string(sessions).unwrap_or_default()
        };
        reply(&yard, &client.start(&yard, "s2"));
        assert!(!heard().contains(&key), "{client:?}: {}", heard());
        reply(&yard, &prompts(client, &yard, "s2", "turn-one", ASKING));
        assert!(heard().contains(&key), "{client:?}: {}", heard());
        if client == Client::Window {
            // The agent reads as the caller its start told it.
            assert!(taken(&yard, "s2"));
        }
        reply(&yard, &client.stop(&yard, "s2", "turn-one"));
        let log = log(&yard, client);
        assert_eq!(told(&log), ["turn.start", "turn.end"], "{client:?}");
    }
}

#[test]
fn a_prompt_that_asks_starts_the_page_server_where_none_runs_and_the_start_that_waited_did_not() {
    for client in BOTH {
        let yard = Started(on_request(Yard::with_spec()));
        let yard = &yard.0;
        let port = free_port();
        let tells = |hook: &Value| {
            let port = port.to_string();
            let args = ["hook", "--provider", "grok-build", "--port", &port];
            let output = yard.run_with(&args, &hook.to_string());
            assert!(output.status.success(), "{}", stderr(&output));
        };
        tells(&client.start(yard, "s2"));
        assert!(!yard.scratch.home().join(".yard/server.json").exists());
        tells(&prompts(client, yard, "s2", "turn-one", ASKING));
        assert_eq!(yard.home_file("server.json")["port"], port, "{client:?}");
    }
}

#[test]
fn a_session_on_a_branch_with_an_assembly_under_way_is_served_without_asking() {
    for client in BOTH {
        let yard = waiting(started_with(Yard::new()));
        let started = reply(&yard, &client.start(&yard, "s2"));
        if client == Client::Window {
            let text = started["additional_context"].as_str().unwrap();
            assert!(text.contains("Yard Log is open"), "{text}");
        }
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let events = queued(&yard, client.host(), "s2");
        assert_eq!(told(&events), ["turn.start"], "{client:?}");
        assert_eq!(asked(&yard), Value::Null, "{client:?}");
    }
}

#[test]
fn a_session_that_writes_yard_log_in_the_middle_of_a_turn_is_served_from_then_on() {
    for client in BOTH {
        let mut yard = waiting(Yard::with_spec());
        yard.git = yard.git.with("M ", SPEC).with("M ", CODE);
        reply(&yard, &client.start(&yard, "s2"));
        reply(&yard, &client.prompt(&yard, "s2", "turn-one"));
        let commit = Tool::Runs("git commit -m both");
        let begins = |call| reply(&yard, &client.begins(&yard, "s2", call, commit));
        assert_eq!(begins("one"), client.allowed(), "{client:?}");
        let written = yard.write("s2", ASK, &["--host", client.host()]);
        assert_eq!(written["outcome"], "written", "{written}");
        client.refusal(&begins("two"));
        reply(&yard, &client.stop(&yard, "s2", "turn-one"));
        let events = queued(&yard, client.host(), "s2");
        let kinds = told(&events);
        assert_eq!(kinds[0], "tool.start two", "{kinds:?}");
        assert_eq!(kinds.last().unwrap(), "turn.end", "{kinds:?}");
        assert_eq!(asked(&yard), Value::Null, "{client:?}");
    }
}

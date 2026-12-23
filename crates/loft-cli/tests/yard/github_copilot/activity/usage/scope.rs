//! Whose requests a session is told to have made: those of its own main agent in the very turn under way,
//! begun by a prompt that Yard Client served, up to when the hook that tells of them happened.

use rusqlite::types::Value as Sql;
use serde_json::{Value, json};

use super::super::super::native::{CLIENTS, all, moment, waiting};
use super::super::super::{answered, but, reply, run_under};
use super::store::{MODEL, Store, TABLE, home, text};
use super::{CLI, LIST, begun, requests, sent, spent, stops, tokens, told};
use crate::common::Scratch;
use crate::common::yard::Yard;
use crate::yard::agents::on_request::on_request;
use crate::yard::grok_build::{SECRET, keeps_none_of, open};

/// The tokens of a request told of as [`Store::row`] counts it.
fn counted() -> Value {
    spent(74, 33, 0, 19)
}

/// The turns the requests that wait are told of in, with what each put out.
fn turns(yard: &Yard) -> Vec<(Value, Value)> {
    let waiting = waiting(yard);
    let requests = requests(&waiting).into_iter();
    requests
        .map(|request| (request["turn"].clone(), request["tokens"]["output"].clone()))
        .collect()
}

/// The request that put out `output`, in the turn the prompt at the second `at` began.
fn turn(at: u8, output: u8) -> (Value, Value) {
    (json!(moment(at, 0)), json!(output))
}

#[test]
fn no_request_of_another_session_of_a_subagent_or_of_an_earlier_turn_is_told_of() {
    let yard = open();
    let store = Store::new(&yard);
    // The session had a turn before Yard Client served it, and a subagent that still runs.
    store.made(0, "2025-12-31T23:59:59.999Z", [100, 0, 0, 1]);
    store.made(0, &moment(1, 0), [100, 0, 0, 2]);
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    for other in ["s3", "S2", "s", ""] {
        store.row(&[("session_id", text(other)), ("turn_index", Sql::Integer(1))]);
    }
    for (agent, call) in [("child", "call"), ("child", ""), ("", "call"), ("", "")] {
        store.row(&[("turn_index", Sql::Integer(1)), ("agent_id", text(agent))]);
        store.row(&[
            ("turn_index", Sql::Integer(1)),
            ("parent_tool_call_id", text(call)),
        ]);
    }
    // One of the earlier turn's is kept late.
    store.made(0, &moment(2, 0), [100, 0, 0, 3]);
    store.made(1, &moment(2, 1), [100, 0, 0, 4]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 2, 2)]);
    store.made(0, &moment(3, 0), [100, 0, 0, 5]);
    store.made(1, &moment(3, 1), [100, 0, 0, 6]);
    // Nor is one of this very turn that was made by the time of its prompt.
    for (at, millis) in [(0, 500), (1, 0)] {
        store.made(1, &moment(at, millis), [100, 0, 0, 7]);
    }
    stops(&yard, 4);
    assert_eq!(turns(&yard), [turn(1, 4), turn(1, 6)]);
}

#[test]
fn an_id_that_differs_from_the_session_s_in_its_capitals_is_another_s_however_the_store_compares() {
    let yard = begun();
    let own = "session_id TEXT NOT NULL";
    let table = TABLE.replace(own, &format!("{own} COLLATE NOCASE"));
    assert_ne!(table, TABLE);
    let store = Store::holding(&home(&yard), &table);
    store.row(&[("session_id", text("S2"))]);
    // Another's earlier turn, and an id it gave, say nothing of this session's.
    let id = text(&uuid::Uuid::new_v4().to_string());
    store.row(&[
        ("session_id", text("S2")),
        ("created_at", text(&moment(0, 0))),
        ("event_id", id.clone()),
    ]);
    store.row(&[("event_id", id), ("output_tokens", Sql::Integer(5))]);
    stops(&yard, 3);
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 5)]);
}

#[test]
fn a_turn_that_cannot_be_told_from_another_adds_nothing_and_the_next_is_told_of() {
    let yard = begun();
    let store = Store::new(&yard);
    // Two turns began since the one prompt that was heard.
    store.made(0, &moment(2, 0), [100, 0, 0, 1]);
    store.made(1, &moment(2, 1), [100, 0, 0, 2]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 2, 2)]);
    stops(&yard, 3);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    all(&yard, &[CLI.prompt(&yard, "s2", 4, "Go on")]);
    store.made(2, &moment(5, 0), [100, 0, 0, 3]);
    stops(&yard, 6);
    assert_eq!(turns(&yard), [turn(4, 3)]);
    // A turn known by its first request takes in no other's, though its own prompt was never heard.
    all(&yard, &[CLI.prompt(&yard, "s2", 7, "Go on")]);
    store.made(3, &moment(8, 0), [100, 0, 0, 4]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "two", LIST), 8, 1)]);
    store.made(4, &moment(8, 2), [100, 0, 0, 5]);
    stops(&yard, 9);
    assert_eq!(turns(&yard).len(), 2);
    assert_eq!(turns(&yard)[1], turn(7, 4));
}

#[test]
fn a_hook_tells_of_no_request_made_after_it_which_a_later_one_tells_of() {
    let yard = begun();
    let store = Store::new(&yard);
    store.made(0, &moment(2, 0), [100, 0, 0, 1]);
    store.made(0, &moment(4, 0), [100, 0, 0, 2]);
    // The clock was set back between the two.
    store.made(0, &moment(2, 5), [100, 0, 0, 3]);
    let begins = CLI.begins(&yard, "s2", "one", LIST);
    all(&yard, &[sent(&begins, 3, 0)]);
    assert_eq!(turns(&yard).len(), 1);
    let ran = CLI.ran(&yard, "s2", ("one", LIST), &json!({}));
    // One that names no time of its own tells of none.
    for at in [
        json!("SECRET"),
        json!("2026-01-01T00:00:09Z"),
        json!(9),
        json!(null),
    ] {
        all(&yard, &[but(&begins, "timestamp", at)]);
    }
    assert_eq!(turns(&yard).len(), 1);
    all(&yard, &[sent(&ran, 4, 0)]);
    let told: Vec<Value> = turns(&yard).into_iter().map(|(_, output)| output).collect();
    assert_eq!(told, [1, 2, 3]);
}

#[test]
fn an_interrupted_turn_s_requests_are_told_of_in_it_as_the_next_prompt_or_the_session_s_end_comes()
{
    for client in CLIENTS {
        let yard = open();
        let store = Store::new(&yard);
        all(&yard, &[client.prompt(&yard, "s2", 1, "Go on")]);
        store.made(0, &moment(2, 0), [100, 0, 0, 1]);
        all(&yard, &[client.prompt(&yard, "s2", 3, "Go on")]);
        store.made(1, &moment(4, 0), [100, 0, 0, 2]);
        all(&yard, &[sent(&client.session_end(&yard, "s2"), 5, 0)]);
        // A request the ended turn never saw is no other turn's.
        store.made(1, &moment(5, 0), [100, 0, 0, 3]);
        all(&yard, &[client.prompt(&yard, "s2", 6, "Go on")]);
        store.made(2, &moment(7, 0), [100, 0, 0, 4]);
        stops(&yard, 8);
        let whole = ["turn.start", "request", "turn.end"].repeat(3);
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
        assert_eq!(turns(&yard), [turn(1, 1), turn(3, 2), turn(6, 4)]);
    }
}

#[test]
fn a_prompt_yard_client_did_not_serve_brings_no_requests_to_the_turn_before_it() {
    let yard = begun();
    let store = Store::new(&yard);
    let outside = Scratch::empty();
    let outside = json!(outside.0.canonicalize().unwrap());
    let elsewhere = but(&CLI.prompt(&yard, "s2", 2, "Go on"), "cwd", outside);
    all(&yard, &[elsewhere]);
    store.made(1, &moment(3, 0), [100, 0, 0, 1]);
    // The agent came back to the tree that uses Loft.
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 4, 0)]);
    stops(&yard, 5);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    assert_eq!(
        told(&waiting(&yard)),
        ["turn.start", "tool.start one", "turn.end"]
    );
    // Nor does the earlier turn's own prompt, told of again.
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    stops(&yard, 5);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    all(&yard, &[CLI.prompt(&yard, "s2", 6, "Go on")]);
    store.made(2, &moment(7, 0), [100, 0, 0, 2]);
    stops(&yard, 8);
    assert_eq!(turns(&yard), [turn(6, 2)]);
}

#[test]
fn a_call_made_outside_the_trees_that_use_loft_leaves_its_turn_the_requests_that_follow() {
    let yard = begun();
    let store = Store::new(&yard);
    let outside = Scratch::empty();
    let outside = json!(outside.0.canonicalize().unwrap());
    let begins = CLI.begins(&yard, "s2", "one", LIST);
    all(&yard, &[sent(&but(&begins, "cwd", outside), 2, 0)]);
    store.made(0, &moment(3, 0), [107, 33, 0, 19]);
    stops(&yard, 4);
    assert_eq!(tokens(&yard), [counted()]);
}

#[test]
fn a_session_that_asks_for_yard_is_told_of_its_requests_from_then_on_alone() {
    let yard = on_request(open());
    let store = Store::new(&yard);
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    store.made(0, &moment(2, 0), [100, 0, 0, 1]);
    stops(&yard, 3);
    reply(&yard, &CLI.prompt(&yard, "s2", 4, "Use Yard"));
    store.made(1, &moment(5, 0), [100, 0, 0, 2]);
    stops(&yard, 6);
    assert_eq!(turns(&yard), [turn(4, 2)]);
    // A turn whose prompt was never heard may have begun before the session was served.
    let yard = open();
    Store::new(&yard).made(0, &moment(2, 0), [100, 0, 0, 1]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 3, 0)]);
    stops(&yard, 4);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
}

#[test]
fn a_request_with_no_reliable_identity_model_turn_or_time_adds_nothing_and_leaks_nothing() {
    let yard = begun();
    let store = Store::holding(&home(&yard), TABLE);
    let long = "m".repeat(129);
    let blob = || Sql::Blob(b"SECRET".to_vec());
    let bad = [
        (
            "event_id",
            vec![
                Sql::Null,
                text(""),
                text("SECRET"),
                text(&"x".repeat(36)),
                blob(),
            ],
        ),
        (
            "model",
            vec![
                text(""),
                text(" "),
                text("SECRET words"),
                text("a\nb"),
                text(&long),
                blob(),
            ],
        ),
        (
            "turn_index",
            vec![Sql::Null, Sql::Integer(-1), Sql::Real(0.5), text("SECRET")],
        ),
        (
            "created_at",
            vec![
                Sql::Null,
                text("SECRET"),
                text("2026-01-01 00:00:01"),
                text("2026-01-01T00:00:01.5000Z"),
                text("2026-01-01T00:00:61.000Z"),
                Sql::Integer(2026),
            ],
        ),
    ];
    for (column, values) in bad {
        for value in values {
            store.row(&[(column, value)]);
        }
    }
    // An id a session gave before names the request it named then.
    let id = text(&uuid::Uuid::new_v4().to_string());
    store.row(&[("event_id", id.clone())]);
    store.row(&[("event_id", id), ("output_tokens", Sql::Integer(5))]);
    stops(&yard, 3);
    assert_eq!(tokens(&yard), [counted()]);
    assert_eq!(requests(&waiting(&yard))[0]["model"], MODEL);
    keeps_none_of(&yard, &[SECRET, &long]);
}

#[test]
fn only_the_home_the_runtime_names_or_else_the_person_s_own_is_read() {
    // The person's own, though the project and the folder of the transcript hold one too.
    let yard = begun();
    let project = yard.scratch.0.join(".copilot");
    let elsewhere = yard.scratch.home().join("elsewhere");
    let _decoys = [&project, &elsewhere].map(|home| {
        let store = Store::in_home(home);
        store.made(0, &moment(2, 0), [100, 0, 0, 1]);
        store
    });
    let stop = sent(&CLI.stop(&yard, "s2"), 3, 0);
    let named = json!(elsewhere.join("events.jsonl"));
    let begins = but(
        &CLI.begins(&yard, "s2", "one", LIST),
        "transcript_path",
        named,
    );
    all(&yard, &[sent(&begins, 2, 0)]);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    // A name that is no absolute path would be read from the project, and none is read for it.
    let _own = {
        let store = Store::new(&yard);
        store.made(0, &moment(2, 0), [100, 0, 0, 2]);
        store
    };
    let ran = sent(&CLI.ran(&yard, "s2", ("one", LIST), &json!({})), 2, 1);
    let under = |hook: &Value, home: &str| {
        let output = run_under(&yard, hook, &[("COPILOT_HOME", home)]);
        assert_eq!(answered(&output), json!({}));
    };
    under(&ran, ".copilot");
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    under(&stop, elsewhere.to_str().unwrap());
    assert_eq!(turns(&yard), [turn(1, 1)]);
    // One that is empty names none.
    let yard = begun();
    let store = Store::in_home(&home(&yard));
    store.made(0, &moment(2, 0), [100, 0, 0, 3]);
    let stop = sent(&CLI.stop(&yard, "s2"), 3, 0);
    run_under(&yard, &stop, &[("COPILOT_HOME", "")]);
    assert_eq!(turns(&yard), [turn(1, 3)]);
}

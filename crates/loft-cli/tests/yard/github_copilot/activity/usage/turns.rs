//! Which turn a request is told of in where a turn before it was interrupted before its first request, which
//! may still come once the next prompt was sent: that one is never the next turn's.

use rusqlite::types::Value as Sql;
use serde_json::{Value, json};

use super::super::super::native::{CLIENTS, all, moment, waiting};
use super::super::super::{HOST, but, context, reply};
use super::scope::{turn, turns};
use super::store::{Store, but_for, home, text};
use super::{CLI, LIST, elsewhere, looks, sent, stops, tokens, told};
use crate::common::yard::Yard;
use crate::yard::agents::on_request::on_request;
use crate::yard::grok_build::{open, state_path};

/// Begins a turn of session `s2` by a prompt at each of the seconds `at`, each but the last interrupted.
fn prompts(yard: &Yard, at: &[u8]) {
    for at in at {
        all(yard, &[CLI.prompt(yard, "s2", *at, "Go on")]);
    }
}

/// Keeps the first request of the runtime's turn `turn`, made at the second `at`, which put out `at`.
fn first(store: &Store, turn: i64, at: u8) {
    store.made(turn, &moment(at, 0), [100, 0, 0, i64::from(at)]);
}

/// The same of a request that took `millis`.
fn took(store: &Store, turn: i64, at: u8, millis: Sql) {
    store.row(&[
        ("turn_index", Sql::Integer(turn)),
        ("created_at", text(&moment(at, 0))),
        ("output_tokens", Sql::Integer(at.into())),
        ("duration_ms", millis),
    ]);
}

/// A repository in which Yard Client waits to be asked, whose session `s2` had a prompt that did not ask at
/// the second 0 and one that does at the second 1.
fn asked() -> Yard {
    let yard = on_request(open());
    all(&yard, &[CLI.prompt(&yard, "s2", 0, "Go on")]);
    let kept = state_path(&yard, HOST, "s2");
    assert!(!kept.exists(), "a session not served is kept");
    reply(&yard, &CLI.prompt(&yard, "s2", 1, "Use Yard"));
    yard
}

/// The prompt at the second `at`, in a folder Yard Client does not serve.
fn unserved(yard: &Yard, at: u8) {
    elsewhere(yard, &CLI.prompt(yard, "s2", at, "Go on"));
}

/// A prompt that gives no time.
fn untimed(yard: &Yard) -> Value {
    but(
        &CLI.prompt(yard, "s2", 3, "Go on"),
        "timestamp",
        json!(null),
    )
}

fn none(yard: &Yard) {
    assert_eq!(tokens(yard), Vec::<Value>::new());
}

#[test]
fn the_late_first_request_of_an_interrupted_turn_is_not_the_next_turn_s_which_has_its_own_once_it_comes()
 {
    for client in CLIENTS {
        let yard = open();
        let store = Store::new(&yard);
        for at in [1, 2] {
            all(&yard, &[client.prompt(&yard, "s2", at, "Go on")]);
        }
        first(&store, 0, 3);
        all(
            &yard,
            &[sent(&client.begins(&yard, "s2", "one", LIST), 4, 0)],
        );
        none(&yard);
        first(&store, 1, 5);
        // The interrupted one goes on to the end.
        first(&store, 0, 6);
        store.made(1, &moment(6, 0), [100, 0, 0, 7]);
        all(&yard, &[sent(&client.stop(&yard, "s2"), 8, 0)]);
        assert_eq!(turns(&yard), [turn(2, 5), turn(2, 7)], "{client:?}");
        let whole = [
            "turn.start",
            "turn.end",
            "turn.start",
            "tool.start one",
            "request",
            "request",
            "turn.end",
        ];
        assert_eq!(told(&waiting(&yard)), whole, "{client:?}");
    }
}

#[test]
fn a_turn_that_may_be_the_interrupted_one_adds_nothing_and_the_turn_after_its_end_is_told_of() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2]);
    // The one turn seen is either of the two.
    first(&store, 0, 3);
    stops(&yard, 4);
    none(&yard);
    prompts(&yard, &[5]);
    first(&store, 1, 6);
    stops(&yard, 7);
    assert_eq!(turns(&yard), [turn(5, 6)]);
}

#[test]
fn as_many_turns_as_were_interrupted_are_seen_before_the_latest_is_told() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2, 3]);
    first(&store, 0, 4);
    looks(&yard, 5);
    first(&store, 1, 6);
    looks(&yard, 7);
    none(&yard);
    first(&store, 2, 8);
    stops(&yard, 9);
    assert_eq!(turns(&yard), [turn(3, 8)]);
    // The end of the last says nothing of the second, which may yet make its first request.
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2, 3]);
    first(&store, 0, 4);
    stops(&yard, 5);
    prompts(&yard, &[6]);
    first(&store, 1, 7);
    looks(&yard, 8);
    none(&yard);
    first(&store, 2, 9);
    stops(&yard, 10);
    assert_eq!(turns(&yard), [turn(6, 9)]);
}

#[test]
fn more_turns_than_prompts_were_heard_tell_of_none() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2]);
    for (turn, at) in [(0, 3), (1, 4), (2, 5)] {
        first(&store, turn, at);
    }
    stops(&yard, 6);
    none(&yard);
}

#[test]
fn a_turn_whose_prompt_yard_client_did_not_serve_may_be_the_interrupted_one() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1]);
    first(&store, 0, 2);
    stops(&yard, 3);
    unserved(&yard, 4);
    prompts(&yard, &[5]);
    first(&store, 1, 6);
    looks(&yard, 7);
    assert_eq!(turns(&yard), [turn(1, 2)]);
    first(&store, 2, 8);
    stops(&yard, 9);
    assert_eq!(turns(&yard), [turn(1, 2), turn(5, 8)]);
    // One that made its first request in time leaves the next no doubt.
    unserved(&yard, 10);
    first(&store, 3, 11);
    prompts(&yard, &[12]);
    first(&store, 4, 13);
    stops(&yard, 14);
    assert_eq!(turns(&yard)[2..], [turn(12, 13)]);
}

#[test]
fn a_prompt_that_gives_no_time_may_have_begun_the_interrupted_turn() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1]);
    first(&store, 0, 2);
    looks(&yard, 2);
    all(&yard, &[untimed(&yard)]);
    prompts(&yard, &[4]);
    first(&store, 1, 5);
    looks(&yard, 6);
    assert_eq!(turns(&yard), [turn(1, 2)]);
    first(&store, 2, 7);
    stops(&yard, 8);
    assert_eq!(turns(&yard), [turn(1, 2), turn(4, 7)]);
}

#[test]
fn a_prompt_not_served_that_gives_no_time_brings_no_requests_to_the_turn_before_it() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1]);
    first(&store, 0, 2);
    looks(&yard, 2);
    elsewhere(&yard, &untimed(&yard));
    first(&store, 1, 4);
    stops(&yard, 5);
    assert_eq!(turns(&yard), [turn(1, 2)]);
}

#[test]
fn requests_kept_only_once_their_turn_had_ended_are_not_the_next_turn_s() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2]);
    stops(&yard, 5);
    prompts(&yard, &[6]);
    first(&store, 0, 3);
    first(&store, 1, 4);
    looks(&yard, 7);
    none(&yard);
    // Nor where the last of them goes on.
    first(&store, 1, 8);
    stops(&yard, 9);
    none(&yard);
}

#[test]
fn a_session_that_ended_leaves_no_request_to_come_of_the_turn_it_interrupted() {
    let yard = open();
    let store = Store::new(&yard);
    prompts(&yard, &[1, 2]);
    all(&yard, &[sent(&CLI.session_end(&yard, "s2"), 3, 0)]);
    context(&yard, &but(&CLI.start(&yard, "s2"), "source", "resume"));
    prompts(&yard, &[4]);
    first(&store, 0, 5);
    stops(&yard, 6);
    assert_eq!(turns(&yard), [turn(4, 5)]);
}

#[test]
fn a_request_that_began_before_the_first_prompt_served_is_not_its_turn_s_which_has_its_own() {
    let yard = asked();
    let store = Store::new(&yard);
    took(&store, 0, 3, Sql::Integer(2500));
    looks(&yard, 4);
    none(&yard);
    took(&store, 1, 5, Sql::Integer(500));
    stops(&yard, 7);
    assert_eq!(turns(&yard), [turn(1, 5)]);
}

#[test]
fn only_a_whole_time_a_request_took_tells_that_it_began_before_its_turn_s_prompt() {
    // The prompt came two seconds before the request was kept.
    let taken = [
        Sql::Null,
        Sql::Integer(0),
        Sql::Integer(1500),
        Sql::Integer(2000),
        // Nothing such a one says is a time.
        Sql::Integer(-2500),
        Sql::Real(2500.5),
        text("2500 SECRET"),
        Sql::Blob(vec![1]),
    ];
    for millis in taken {
        let yard = asked();
        took(&Store::new(&yard), 0, 3, millis.clone());
        stops(&yard, 4);
        assert_eq!(turns(&yard), [turn(1, 3)], "{millis:?}");
    }
    for millis in [2001, 2500, 90_000_000, i64::MAX] {
        let yard = asked();
        took(&Store::new(&yard), 0, 3, Sql::Integer(millis));
        stops(&yard, 4);
        assert_eq!(turns(&yard), [], "{millis}");
    }
}

#[test]
fn a_store_that_keeps_no_time_a_request_took_goes_by_when_it_was_kept() {
    let yard = asked();
    let store = Store::holding(&home(&yard), &but_for("duration_ms INTEGER,", ""));
    first(&store, 0, 3);
    stops(&yard, 4);
    assert_eq!(turns(&yard), [turn(1, 3)]);
}

#[test]
fn a_turn_that_began_before_yard_client_served_is_none_of_those_an_interrupted_one_is_told_from() {
    let yard = asked();
    let store = Store::new(&yard);
    prompts(&yard, &[2]);
    // One of before, one of the interrupted turn, which is not the latest's though two were heard.
    took(&store, 0, 3, Sql::Integer(2500));
    took(&store, 1, 4, Sql::Integer(2500));
    looks(&yard, 5);
    none(&yard);
    took(&store, 2, 6, Sql::Integer(500));
    stops(&yard, 7);
    assert_eq!(turns(&yard), [turn(2, 6)]);
}

#[test]
fn as_many_turns_as_prompts_tell_of_none_where_the_last_began_before_the_latest_prompt() {
    let yard = asked();
    let store = Store::new(&yard);
    prompts(&yard, &[2]);
    first(&store, 0, 3);
    took(&store, 1, 4, Sql::Integer(2500));
    looks(&yard, 5);
    // It goes on, and is still not the latest prompt's.
    took(&store, 1, 6, Sql::Integer(500));
    stops(&yard, 7);
    none(&yard);
}

#[test]
fn a_turn_whose_known_request_is_followed_by_an_earlier_one_adds_only_its_own() {
    let yard = asked();
    let store = Store::new(&yard);
    first(&store, 0, 3);
    looks(&yard, 4);
    took(&store, 0, 5, Sql::Integer(4500));
    took(&store, 0, 6, Sql::Integer(500));
    stops(&yard, 7);
    assert_eq!(turns(&yard), [turn(1, 3), turn(1, 6)]);
}

#[test]
fn a_subagent_at_work_since_before_the_prompt_hides_none_of_its_turn_s_requests() {
    let yard = asked();
    let store = Store::new(&yard);
    store.row(&[
        ("agent_id", text("child")),
        ("created_at", text(&moment(3, 0))),
        ("duration_ms", Sql::Integer(2500)),
    ]);
    took(&store, 0, 4, Sql::Integer(500));
    stops(&yard, 5);
    assert_eq!(turns(&yard), [turn(1, 4)]);
}

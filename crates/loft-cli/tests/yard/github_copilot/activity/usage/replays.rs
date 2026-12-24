//! A prompt the runtime tells of again, however late: it begins no turn, ends none and takes nothing from
//! the one under way, whose calls and requests stay its own. The time of a prompt tells which came last.

use std::slice::from_ref;

use serde_json::{Value, json};

use super::super::super::native::{CLIENTS, all, moment, waiting};
use super::super::super::{HOST, but, context};
use super::scope::{turn, turns};
use super::store::Store;
use super::{CLI, LIST, forgets, open, sent, stops, told};
use crate::common::yard::Yard;
use crate::yard::agents::on_request::on_request;
use crate::yard::grok_build::{state, stopped};

/// The prompt of session `s2` `millis` after the second `at`.
fn prompt(yard: &Yard, at: u8, millis: u16) -> Value {
    sent(&CLI.prompt(yard, "s2", 1, "Go on"), at, millis)
}

/// Asserts that prompts at the second 4 and before it, told of now, change nothing the provider keeps of the
/// session, whose latest prompt came at the second 4.
fn none_changes(yard: &Yard, case: &str) {
    let before = state(yard, HOST, "s2");
    for (at, millis) in [(4, 0), (3, 999), (1, 0), (0, 0)] {
        all(yard, &[prompt(yard, at, millis)]);
        let after = state(yard, HOST, "s2");
        assert!(after == before, "{case}: {at}.{millis}: {after}");
    }
}

/// The kinds of the events that wait, each with the turn it names.
fn of_turns(yard: &Yard) -> Vec<(String, Value)> {
    let events = waiting(yard);
    let named = told(&events).into_iter().zip(&events);
    named
        .map(|(told, event)| (told, event["turn"].clone()))
        .collect()
}

/// `kinds`, each in the turn the prompt at the second `at` began.
fn in_turn(at: u8, kinds: &[&str]) -> Vec<(String, Value)> {
    let kinds = kinds.iter();
    kinds
        .map(|kind| ((*kind).to_owned(), json!(moment(at, 0))))
        .collect()
}

#[test]
fn an_earlier_prompt_told_of_again_leaves_the_turn_under_way_its_calls_and_its_requests() {
    for client in CLIENTS {
        let yard = open();
        let store = Store::new(&yard);
        let first = client.prompt(&yard, "s2", 1, "Go on");
        let stop = client.stop(&yard, "s2");
        let begins = client.begins(&yard, "s2", "one", LIST);
        let ran = client.ran(&yard, "s2", ("one", LIST), &json!({}));
        all(&yard, from_ref(&first));
        store.made(0, &moment(2, 0), [100, 0, 0, 2]);
        all(&yard, &[sent(&stop, 3, 0)]);
        all(&yard, &[client.prompt(&yard, "s2", 4, "Go on")]);
        all(&yard, from_ref(&first));
        store.made(1, &moment(5, 0), [100, 0, 0, 5]);
        all(&yard, &[sent(&begins, 6, 0), first, sent(&ran, 7, 0)]);
        store.made(1, &moment(8, 0), [100, 0, 0, 8]);
        all(&yard, &[sent(&stop, 9, 0)]);
        let one = in_turn(1, &["turn.start", "request", "turn.end"]);
        let two = [
            "turn.start",
            "request",
            "tool.start one",
            "tool.end one",
            "request",
            "turn.end",
        ];
        assert_eq!(
            of_turns(&yard),
            [one, in_turn(4, &two)].concat(),
            "{client:?}"
        );
        assert_eq!(turns(&yard), [turn(1, 2), turn(4, 5), turn(4, 8)]);
    }
}

#[test]
fn a_prompt_no_later_than_the_latest_changes_nothing_while_its_turn_runs_and_once_it_ended() {
    // No database tells of requests here, as in Visual Studio Code.
    let yard = open();
    all(&yard, &[prompt(&yard, 1, 0)]);
    stops(&yard, 2);
    all(&yard, &[prompt(&yard, 4, 0)]);
    none_changes(&yard, "begun");
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 5, 0)]);
    none_changes(&yard, "at work");
    stops(&yard, 6);
    none_changes(&yard, "stopped");
    all(&yard, &[sent(&CLI.session_end(&yard, "s2"), 7, 0)]);
    none_changes(&yard, "over");
    context(&yard, &but(&CLI.start(&yard, "s2"), "source", "resume"));
    none_changes(&yard, "resumed");
    // The least later one is a new one.
    all(&yard, &[prompt(&yard, 4, 1)]);
    let last = of_turns(&yard).pop();
    assert_eq!(last, Some(("turn.start".to_owned(), json!(moment(4, 1)))));
}

#[test]
fn a_session_kept_with_no_word_of_its_requests_knows_its_latest_prompt_all_the_same() {
    for ended in [false, true] {
        let yard = open();
        all(&yard, &[prompt(&yard, 4, 0)]);
        if ended {
            stops(&yard, 5);
        }
        forgets(&yard);
        for at in [1, 4] {
            all(&yard, &[prompt(&yard, at, 0)]);
        }
        let store = Store::new(&yard);
        if !ended {
            store.made(0, &moment(6, 0), [100, 0, 0, 6]);
            all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 7, 0)]);
            assert_eq!(turns(&yard), [turn(4, 6)]);
        }
        let starts = told(&waiting(&yard)).into_iter();
        let starts = starts.filter(|kind| kind == "turn.start").count();
        assert_eq!(starts, 1, "ended: {ended}");
        // No turn before the next one is left whose request that turn's first could be.
        all(&yard, &[prompt(&yard, 8, 0)]);
        store.made(1, &moment(9, 0), [100, 0, 0, 9]);
        stops(&yard, 10);
        assert_eq!(turns(&yard).last(), Some(&turn(8, 9)), "ended: {ended}");
    }
}

#[test]
fn a_prompt_told_of_again_ends_no_turn_whose_own_prompt_gave_no_time() {
    let yard = open();
    let untimed = but(&prompt(&yard, 1, 0), "timestamp", json!(null));
    all(&yard, &[prompt(&yard, 4, 0), untimed.clone()]);
    none_changes(&yard, "untimed");
    // Nothing tells whether such a prompt is a new one.
    all(&yard, &[untimed]);
    let whole = [
        "turn.start",
        "turn.end",
        "turn.start",
        "turn.end",
        "turn.start",
    ];
    assert_eq!(told(&waiting(&yard)), whole);
}

#[test]
fn a_prompt_that_asks_for_yard_is_briefed_again_when_told_of_again_and_begins_one_turn() {
    // A branch with no Yard Log keeps no read, by which a request that is told of again is answered.
    let yard = on_request(Yard::new());
    stopped(&yard);
    let asks = CLI.prompt(&yard, "s2", 4, "Use Yard");
    let briefed = |when: &str| {
        let text = context(&yard, &asks);
        assert!(text.contains("no Yard Log yet"), "{when}: {text}");
    };
    briefed("first");
    briefed("under way");
    stops(&yard, 5);
    briefed("ended");
    assert_eq!(told(&waiting(&yard)), ["turn.start", "turn.end"]);
}

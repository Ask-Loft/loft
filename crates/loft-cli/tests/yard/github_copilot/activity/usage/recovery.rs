//! What a session forgot of the requests it told of, and a database that is another by now: no request
//! counts twice, and a new one counts.

use std::fs;

use rusqlite::types::Value as Sql;
use serde_json::Value;

use super::super::super::native::{all, moment, waiting};
use super::super::super::{HOST, log};
use super::scope::{turn, turns};
use super::store::{ID, Store, file, home, text};
use super::{CLI, begun, forgets, looks, outputs, sent, serves, stops};
use crate::common::yard::Yard;
use crate::yard::grok_build::{keeps_none_of, state};

/// Keeps a request of the runtime's turn `turn`, which it calls `id`, made at the second `at` and
/// putting out as much.
fn made(store: &Store, turn: i64, id: &str, at: u8) {
    store.row(&[
        ("turn_index", Sql::Integer(turn)),
        ("event_id", text(id)),
        ("created_at", text(&moment(at, 0))),
        ("output_tokens", Sql::Integer(at.into())),
    ]);
}

/// Another database in the place of `store`, as the runtime begins one, whose rows count from one again.
fn anew(yard: &Yard, store: Store) -> Store {
    drop(store);
    fs::remove_file(file(&home(yard))).unwrap();
    Store::new(yard)
}

/// What each request put out that the page server kept of session `s2`.
fn counted(yard: &Yard) -> Vec<i64> {
    outputs(&log(yard, "s2"))
}

#[test]
fn a_session_that_forgot_which_requests_it_told_of_has_each_counted_once() {
    let yard = begun();
    let _served = serves(&yard);
    let store = Store::new(&yard);
    made(&store, 0, ID, 2);
    looks(&yard, 3);
    assert_eq!(counted(&yard), [2]);
    forgets(&yard);
    store.made(0, &moment(4, 0), [107, 33, 0, 4]);
    stops(&yard, 5);
    assert_eq!(counted(&yard), [2, 4]);
    assert_eq!(waiting(&yard), Vec::<Value>::new());
    keeps_none_of(&yard, &[ID, &ID.to_uppercase()]);
}

#[test]
fn a_request_s_event_goes_by_one_id_that_is_its_session_s_alone_and_does_not_give_the_runtime_s() {
    let id = |session: &str, spelled: &str| {
        let yard = begun();
        all(&yard, &[CLI.prompt(&yard, session, 1, "Go on")]);
        let store = Store::new(&yard);
        store.row(&[("session_id", text(session)), ("event_id", text(spelled))]);
        all(&yard, &[sent(&CLI.stop(&yard, session), 3, 0)]);
        keeps_none_of(&yard, &[spelled]);
        let kept = state(&yard, HOST, session);
        let request = kept["events"].as_array().unwrap().iter();
        let mut request = request.filter(|event| event["kind"] == "request");
        request.next().unwrap()["eventId"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let own = id("s2", ID);
    assert_eq!(id("s2", ID), own);
    assert_eq!(id("s2", &ID.to_uppercase()), own);
    assert_ne!(id("s3", ID), own);
}

#[test]
fn a_database_begun_anew_has_the_requests_of_the_turns_after_it_counted() {
    let yard = begun();
    let store = Store::new(&yard);
    for _ in 0..3 {
        store.made(5, &moment(2, 0), [100, 0, 0, 2]);
    }
    stops(&yard, 3);
    all(&yard, &[CLI.prompt(&yard, "s2", 4, "Go on")]);
    let store = anew(&yard, store);
    // The turns are counted from none again too.
    store.made(0, &moment(5, 0), [100, 0, 0, 5]);
    looks(&yard, 6);
    let two = || [turn(1, 2), turn(1, 2), turn(1, 2), turn(4, 5)].to_vec();
    assert_eq!(turns(&yard), two());
    // Within the turn as well, whose number is known.
    let store = anew(&yard, store);
    store.made(3, &moment(7, 0), [100, 0, 0, 7]);
    stops(&yard, 8);
    assert_eq!(turns(&yard), [two(), vec![turn(4, 7)]].concat());
}

#[test]
fn a_database_that_holds_the_same_requests_in_other_rows_has_none_counted_again() {
    let yard = begun();
    let _served = serves(&yard);
    let store = Store::new(&yard);
    made(&store, 0, ID, 2);
    looks(&yard, 3);
    let store = anew(&yard, store);
    store.made(0, "2025-12-31T00:00:00.000Z", [100, 0, 0, 1]);
    made(&store, 1, &ID.to_uppercase(), 2);
    store.made(1, &moment(4, 0), [107, 33, 0, 4]);
    stops(&yard, 5);
    assert_eq!(counted(&yard), [2, 4]);
    // Nor does the turn told of again.
    all(&yard, &[CLI.prompt(&yard, "s2", 1, "Go on")]);
    stops(&yard, 5);
    assert_eq!(counted(&yard), [2, 4]);
}

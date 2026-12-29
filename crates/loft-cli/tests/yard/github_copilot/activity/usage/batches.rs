//! Many requests at once, and rows among them that tell of none: each request is told of all the same, or
//! none of them where their turn cannot be told.

use std::collections::BTreeSet;

use rusqlite::types::Value as Sql;
use serde_json::Value;

use super::super::super::log;
use super::super::super::native::{moment, waiting};
use super::store::{ID, Store, TABLE, home, text};
use super::{begun, looks, outputs, serves, spent, stops, tokens};
use crate::common::yard::Yard;

/// Keeps `many` requests of the runtime's turn `turn`, whose outputs count them from `first`.
fn keeps(store: &Store, turn: i64, first: i64, many: i64) {
    store.database.execute_batch("BEGIN").unwrap();
    for output in first..first + many {
        store.made(turn, &moment(2, 0), [5000, 0, 0, output]);
    }
    store.database.execute_batch("COMMIT").unwrap();
}

/// What each request put out that waits for a page server.
fn waits(yard: &Yard) -> Vec<i64> {
    outputs(&waiting(yard))
}

#[test]
fn every_request_a_turn_s_end_finds_is_told_of_however_many_no_hook_told_of_before() {
    for many in [257, 600] {
        let yard = begun();
        keeps(&Store::new(&yard), 0, 1, many);
        stops(&yard, 3);
        let told = waits(&yard);
        assert!(told == (1..=many).collect::<Vec<_>>(), "{}", told.len());
    }
}

#[test]
fn more_requests_than_one_hook_takes_in_are_all_told_of_by_the_hooks_after_it() {
    let yard = begun();
    let _served = serves(&yard);
    keeps(&Store::new(&yard), 0, 1, 1100);
    looks(&yard, 3);
    // What the page server had no time to say it took waits beside what its log holds.
    let told = || {
        let mut events = [log(&yard, "s2"), waiting(&yard)].concat();
        let mut ids = BTreeSet::new();
        events.retain(|event| ids.insert(event["eventId"].to_string()));
        outputs(&events)
    };
    assert!(told() == (1..=900).collect::<Vec<_>>(), "{}", told().len());
    stops(&yard, 4);
    assert!(told() == (1..=1100).collect::<Vec<_>>(), "{}", told().len());
}

#[test]
fn a_second_turn_is_seen_behind_however_many_requests_of_the_first_and_none_is_told_of() {
    let yard = begun();
    let store = Store::new(&yard);
    keeps(&store, 0, 1, 1200);
    keeps(&store, 1, 1201, 1);
    stops(&yard, 3);
    assert_eq!(waits(&yard), Vec::<i64>::new());
}

#[test]
fn a_long_session_s_new_request_is_found_after_twenty_thousand_earlier_ones() {
    let yard = begun();
    let store = Store::new(&yard);
    let many =
        "WITH RECURSIVE each(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM each WHERE n < 20000)
        INSERT INTO assistant_usage_events (session_id, turn_index, model, created_at, event_id)
        SELECT 's2', n / 20, 'fixture-model', '2025-12-31T00:00:00.000Z',
            printf('%08x-89ab-4def-8123-456789abcdef', n) FROM each";
    store.database.execute(many, []).unwrap();
    store.made(1001, &moment(2, 0), [100, 0, 0, 1]);
    stops(&yard, 3);
    assert_eq!(waits(&yard), [1]);
}

#[test]
fn an_earlier_turn_is_known_by_its_requests_in_whatever_order_they_were_kept() {
    let turn = |turn: i64| ("turn_index", Sql::Integer(turn));
    let before = || ("created_at", text("2025-12-31T00:00:00.000Z"));
    let agent = ("agent_id", text("agent-1"));
    let unread = ("created_at", text("2025-12-31 00:00:00.0000"));
    let cases = [
        ("an earlier turn", vec![turn(4), before()], vec![1]),
        ("the same turn", vec![turn(5), before()], vec![]),
        ("a later turn", vec![turn(6), before()], vec![]),
        ("a subagent's", vec![turn(5), before(), agent], vec![]),
        ("no time", vec![turn(6), unread], vec![1]),
        (
            "no turn",
            vec![("turn_index", text("x")), before()],
            vec![1],
        ),
    ];
    for (case, row, told) in cases {
        for kept_first in [true, false] {
            let yard = begun();
            let store = Store::new(&yard);
            if kept_first {
                store.row(&row);
            }
            store.made(5, &moment(2, 0), [100, 0, 0, 1]);
            if !kept_first {
                store.row(&row);
            }
            stops(&yard, 3);
            assert_eq!(waits(&yard), told, "{case}, kept first: {kept_first}");
        }
    }
}

#[test]
fn rows_that_tell_of_no_request_hide_none_after_them() {
    // Text that is none, as a damaged row may hold.
    let broken = |yard: &Yard, column: &str, length: usize| {
        let store = Store::new(yard);
        store.made(0, &moment(2, 0), [100, 0, 0, 1]);
        store.made(0, &moment(2, 0), [100, 0, 0, 2]);
        let hex = "80".repeat(length);
        let breaks = format!(
            "UPDATE assistant_usage_events SET {column} = CAST(x'{hex}' AS TEXT) WHERE id = 2"
        );
        assert_eq!(store.database.execute(&breaks, []).unwrap(), 1);
        store.made(0, &moment(2, 0), [100, 0, 0, 3]);
    };
    for (column, length) in [("model", 1), ("created_at", 24), ("event_id", 36)] {
        let yard = begun();
        broken(&yard, column, length);
        stops(&yard, 3);
        assert_eq!(waits(&yard), [1, 3], "{column}");
    }
    // Many more of them than a hook takes in requests.
    for (column, value) in [("event_id", None), ("model", Some(text("SECRET words")))] {
        let yard = begun();
        let store = Store::new(&yard);
        store.database.execute_batch("BEGIN").unwrap();
        for _ in 0..1200 {
            let id = uuid::Uuid::new_v4().to_string();
            let value = value
                .clone()
                .unwrap_or_else(|| text(&format!("x{}", &id[1..])));
            store.row(&[(column, value)]);
        }
        store.database.execute_batch("COMMIT").unwrap();
        store.made(0, &moment(2, 0), [100, 0, 0, 1]);
        stops(&yard, 3);
        assert_eq!(waits(&yard), [1], "{column}");
    }
}

#[test]
fn one_id_names_one_request_whether_its_letters_are_small_or_capitals() {
    let mixed = ID.replacen('a', "A", 1);
    let spelled = [ID.to_owned(), ID.to_uppercase(), mixed];
    let row = |store: &Store, id: &str, output: i64| {
        store.row(&[
            ("event_id", text(id)),
            ("output_tokens", Sql::Integer(output)),
        ]);
    };
    for first in &spelled {
        let yard = begun();
        // No index holds an id once.
        let store = Store::holding(&home(&yard), TABLE);
        row(&store, first, 1);
        for (output, id) in (2..).zip(&spelled) {
            row(&store, id, output);
        }
        stops(&yard, 3);
        assert_eq!(waits(&yard), [1], "{first}");
    }
    // The first was told of by a hook before.
    let yard = begun();
    let store = Store::holding(&home(&yard), TABLE);
    row(&store, ID, 1);
    looks(&yard, 2);
    row(&store, &ID.to_uppercase(), 2);
    store.made(0, &moment(2, 0), [100, 0, 0, 3]);
    stops(&yard, 3);
    assert_eq!(waits(&yard), [1, 3]);
    let last: &Value = &tokens(&yard)[1];
    assert_eq!(*last, spent(100, 0, 0, 3));
}

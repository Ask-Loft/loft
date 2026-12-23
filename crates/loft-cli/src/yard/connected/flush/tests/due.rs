//! Whether a flush is due at a beat of the Codex worker: for an address there is a token for, that
//! is not paused and has an entry waiting that is not put off.

use std::cell::Cell;
use std::fs;

use serde_json::json;
use yardlog_store::home::Home;

use super::super::due;
use super::{Fresh, address};

/// The home of Yard in a fresh directory.
fn home() -> (Home, Fresh) {
    let fresh = Fresh::new("loft-due");
    (Home::at(&fresh.0), fresh)
}

/// Whether a flush for `endpoints` is due at `now`.
fn is_due(home: &Home, endpoints: &[&str], now: u64) -> bool {
    due(
        home,
        || endpoints.iter().map(|one| address(one)).collect(),
        now,
    )
}

/// Puts an entry of `format` for `endpoint` into the outbox of `home`, named by `key`.
fn put(home: &Home, endpoint: &str, key: &str, format: &str) {
    let dir = &home.outbox_dir();
    fs::create_dir_all(dir).unwrap();
    let record = format!(r#"{{"record":"version","version":{{"key":"{key}"}}}}"#);
    let mut entry: serde_json::Value =
        serde_json::from_str(&yardlog::codec::connected::entry::write(endpoint, &record)).unwrap();
    entry["format"] = json!(format);
    fs::write(dir.join(format!("{key}.json")), entry.to_string()).unwrap();
}

/// Writes `record` as the last run for `endpoint` in `home`.
fn recorded(home: &Home, endpoint: &str, record: &serde_json::Value) {
    fs::create_dir_all(home.dir()).unwrap();
    fs::write(
        home.dir().join("flush.json"),
        json!({ endpoint: record }).to_string(),
    )
    .unwrap();
}

const ADDRESS: &str = "http://127.0.0.1:1";

#[test]
fn a_flush_is_due_once_an_entry_for_the_address_waits() {
    let (home, _fresh) = home();
    assert!(!is_due(&home, &[ADDRESS], 0));
    put(
        &home,
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
        "yardlog-outbox/1",
    );
    assert!(is_due(&home, &[ADDRESS], 0));
}

#[test]
fn the_addresses_are_asked_for_only_where_the_outbox_holds_an_entry() {
    let (home, _fresh) = home();
    let asked = Cell::new(0);
    let is_due = || {
        let given = || {
            asked.set(asked.get() + 1);
            vec![address(ADDRESS)]
        };
        due(&home, given, 0)
    };
    assert!(!is_due());
    let dead = home.outbox_dir().join("dead");
    fs::create_dir_all(&dead).unwrap();
    fs::write(dead.join("a.json"), "{}").unwrap();
    assert!(!is_due());
    assert_eq!(asked.get(), 0);
    let key = "00000000-0000-7000-8000-000000000001";
    put(&home, ADDRESS, key, "yardlog-outbox/1");
    assert!(is_due());
    assert_eq!(asked.get(), 1);
}

#[test]
fn no_flush_is_due_with_no_address_to_send_to() {
    let (home, _fresh) = home();
    put(
        &home,
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
        "yardlog-outbox/1",
    );
    assert!(!is_due(&home, &[], 0));
}

#[test]
fn a_flush_is_due_for_any_of_its_addresses_that_is_not_paused() {
    let other = "http://127.0.0.1:2";
    let (home, _fresh) = home();
    for (endpoint, key) in [(ADDRESS, 1), (other, 2)] {
        let key = format!("00000000-0000-7000-8000-{key:012}");
        put(&home, endpoint, &key, "yardlog-outbox/1");
    }
    recorded(
        &home,
        ADDRESS,
        &json!({"ended": "2026-01-01T00:00:00Z", "outcome": "paused", "notBefore": "2026-01-01T00:02:00Z"}),
    );
    let at = 1_767_225_600;
    assert!(!is_due(&home, &[ADDRESS], at));
    assert!(is_due(&home, &[ADDRESS, other], at));
}

#[test]
fn no_flush_is_due_for_entries_of_another_address_or_of_a_newer_format() {
    let (home, _fresh) = home();
    put(
        &home,
        "http://127.0.0.1:2",
        "00000000-0000-7000-8000-000000000001",
        "yardlog-outbox/1",
    );
    put(
        &home,
        ADDRESS,
        "00000000-0000-7000-8000-000000000002",
        "yardlog-outbox/9",
    );
    assert!(!is_due(&home, &[ADDRESS], 0));
}

#[test]
fn no_flush_is_due_for_entries_yard_server_will_take_later_alone() {
    let (home, _fresh) = home();
    let key = "00000000-0000-7000-8000-000000000001";
    put(&home, ADDRESS, key, "yardlog-outbox/1");
    recorded(
        &home,
        ADDRESS,
        &json!({"ended": "2026-01-01T00:00:00Z", "outcome": "sent", "later": {key: "unknown_report_version"}}),
    );
    assert!(!is_due(&home, &[ADDRESS], 0));
    put(
        &home,
        ADDRESS,
        "00000000-0000-7000-8000-000000000002",
        "yardlog-outbox/1",
    );
    assert!(is_due(&home, &[ADDRESS], 0));
}

#[test]
fn no_flush_is_due_before_the_time_yard_server_asked_to_come_back_after() {
    let (home, _fresh) = home();
    put(
        &home,
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
        "yardlog-outbox/1",
    );
    recorded(
        &home,
        ADDRESS,
        &json!({"ended": "2026-01-01T00:00:00Z", "outcome": "paused", "notBefore": "2026-01-01T00:02:00Z"}),
    );
    let at = 1_767_225_600;
    assert!(!is_due(&home, &[ADDRESS], at + 119));
    assert!(is_due(&home, &[ADDRESS], at + 120));
}

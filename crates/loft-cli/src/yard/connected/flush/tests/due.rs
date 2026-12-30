//! Whether a flush is due at a beat of the Codex worker: for an address there is a token for, that
//! is not paused and has an entry waiting that is not put off.

use std::cell::Cell;
use std::fs;

use serde_json::json;
use yardlog_store::home::Home;

use super::super::due_for;
use super::{Fresh, address, entry};

/// The home of Yard in a fresh directory.
fn home() -> (Home, Fresh) {
    let fresh = Fresh::new("loft-due");
    (Home::at(&fresh.0), fresh)
}

/// Whether a flush for `endpoints` is due at `now`.
fn is_due(home: &Home, endpoints: &[&str], now: u64) -> bool {
    due_for(
        home,
        || endpoints.iter().map(|one| address(one)).collect(),
        now,
    )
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

/// `2026-01-01T00:00:00Z`, when the runs recorded here ended, in seconds since the Unix epoch.
const ENDED: u64 = 1_767_225_600;

#[test]
fn a_flush_is_due_once_an_entry_for_the_address_waits() {
    let (home, _fresh) = home();
    assert!(!is_due(&home, &[ADDRESS], 0));
    entry(
        &home.outbox_dir(),
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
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
        due_for(&home, given, 0)
    };
    assert!(!is_due());
    let dead = home.outbox_dir().join("dead");
    fs::create_dir_all(&dead).unwrap();
    fs::write(dead.join("a.json"), "{}").unwrap();
    assert!(!is_due());
    assert_eq!(asked.get(), 0);
    let key = "00000000-0000-7000-8000-000000000001";
    entry(&home.outbox_dir(), ADDRESS, key);
    assert!(is_due());
    assert_eq!(asked.get(), 1);
}

#[test]
fn no_flush_is_due_with_no_address_to_send_to() {
    let (home, _fresh) = home();
    entry(
        &home.outbox_dir(),
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
    );
    assert!(!is_due(&home, &[], 0));
}

#[test]
fn a_flush_is_due_for_any_of_its_addresses_that_is_not_paused() {
    let other = "http://127.0.0.1:2";
    let (home, _fresh) = home();
    for (endpoint, key) in [(ADDRESS, 1), (other, 2)] {
        let key = format!("00000000-0000-7000-8000-{key:012}");
        entry(&home.outbox_dir(), endpoint, &key);
    }
    recorded(
        &home,
        ADDRESS,
        &json!({"ended": "2026-01-01T00:00:00Z", "outcome": "paused", "notBefore": "2026-01-01T00:02:00Z"}),
    );
    assert!(!is_due(&home, &[ADDRESS], ENDED));
    assert!(is_due(&home, &[ADDRESS, other], ENDED));
}

#[test]
fn no_flush_is_due_for_entries_of_another_address_or_of_a_newer_format() {
    let (home, _fresh) = home();
    entry(
        &home.outbox_dir(),
        "http://127.0.0.1:2",
        "00000000-0000-7000-8000-000000000001",
    );
    let newer = entry(
        &home.outbox_dir(),
        ADDRESS,
        "00000000-0000-7000-8000-000000000002",
    );
    let text = fs::read_to_string(&newer).unwrap();
    fs::write(&newer, text.replace("yardlog-outbox/1", "yardlog-outbox/9")).unwrap();
    assert!(!is_due(&home, &[ADDRESS], 0));
}

#[test]
fn no_flush_is_due_for_entries_put_off_until_later_alone_before_their_time() {
    let (home, _fresh) = home();
    let key = "00000000-0000-7000-8000-000000000001";
    entry(&home.outbox_dir(), ADDRESS, key);
    recorded(
        &home,
        ADDRESS,
        &json!({
            "ended": "2026-01-01T00:00:00Z", "outcome": "sent",
            "later": {key: "unknown_report_version"}, "laterNotBefore": "2026-01-01T01:00:00Z",
        }),
    );
    assert!(!is_due(&home, &[ADDRESS], ENDED));
    assert!(!is_due(&home, &[ADDRESS], ENDED + 3599));
    entry(
        &home.outbox_dir(),
        ADDRESS,
        "00000000-0000-7000-8000-000000000002",
    );
    assert!(is_due(&home, &[ADDRESS], ENDED));
}

#[test]
fn a_flush_is_due_once_the_time_of_the_entries_put_off_has_come_until_one_fails_or_marks_again() {
    let (home, _fresh) = home();
    let key = "00000000-0000-7000-8000-000000000001";
    entry(&home.outbox_dir(), ADDRESS, key);
    let last = |outcome: &str, not_before: Option<&str>, later_not_before: Option<&str>| {
        let record = json!({
            "ended": "2026-01-01T00:00:00Z", "outcome": outcome, "notBefore": not_before,
            "later": {key: "403 forbidden"}, "laterNotBefore": later_not_before,
        });
        recorded(&home, ADDRESS, &record);
    };
    last("sent", None, Some("2026-01-01T01:00:00Z"));
    assert!(is_due(&home, &[ADDRESS], ENDED + 3600));
    // That flush failed, and its pause covers the entry.
    last("failed", Some("2026-01-01T01:00:05Z"), None);
    assert!(!is_due(&home, &[ADDRESS], ENDED + 3604));
    assert!(is_due(&home, &[ADDRESS], ENDED + 3605));
    // It marked the entry again, for another hour.
    last("sent", None, Some("2026-01-01T02:00:00Z"));
    assert!(!is_due(&home, &[ADDRESS], ENDED + 3605));
}

#[test]
fn no_flush_is_due_before_the_time_yard_server_asked_to_come_back_after() {
    let (home, _fresh) = home();
    entry(
        &home.outbox_dir(),
        ADDRESS,
        "00000000-0000-7000-8000-000000000001",
    );
    recorded(
        &home,
        ADDRESS,
        &json!({"ended": "2026-01-01T00:00:00Z", "outcome": "paused", "notBefore": "2026-01-01T00:02:00Z"}),
    );
    assert!(!is_due(&home, &[ADDRESS], ENDED + 119));
    assert!(is_due(&home, &[ADDRESS], ENDED + 120));
}

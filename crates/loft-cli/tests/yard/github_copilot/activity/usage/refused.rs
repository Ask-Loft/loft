//! A database that is missing, busy, of another layout or none at all leaves a hook's reply, the guards'
//! judgment and the rest of the session's activity as they are, and in time; and one that is read is
//! left as it was.

use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};

use super::super::super::native::{COMMIT, all, moment, refusal, waiting};
use super::super::super::{answered, reply_within, run_under};
use super::store::{Store, TABLE, but_for, file, home};
use super::{CLI, LIST, begun, requests, sent, spent, stops, tokens, told};
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;
use crate::yard::grok_build::{SECRET, keeps_none_of, refusing};

/// The longest a hook may take that waits for nothing, on a machine that runs much beside it: less than
/// the five seconds a reader of SQLite here waits for a database that is busy, unless told not to.
const SOON: Duration = Duration::from_secs(4);

/// Asserts that a session whose Copilot home `prepare` fills is guarded and told of as one with no
/// database, and that no request is made up for it.
fn goes_on_without<T>(case: &str, prepare: impl FnOnce(&Path) -> T) {
    // These hooks include the deliberately slow query that must run out of real time.
    let mut yard = refusing(begun());
    yard.clock = software_plant::Clock::fixed(crate::common::EPOCH);
    let home = home(&yard);
    fs::create_dir_all(&home).unwrap();
    let held = prepare(&home);
    let begins = sent(&CLI.begins(&yard, "s2", "one", COMMIT), 3, 0);
    let words = refusal(&reply_within(&yard, &begins, SOON));
    assert!(
        words.contains("spec-and-code-in-one-commit"),
        "{case}: {words}"
    );
    let begins = sent(&CLI.begins(&yard, "s2", "two", LIST), 4, 0);
    let ran = sent(&CLI.ran(&yard, "s2", ("two", LIST), &json!({})), 5, 0);
    for hook in [begins, ran, sent(&CLI.stop(&yard, "s2"), 6, 0)] {
        assert_eq!(reply_within(&yard, &hook, SOON), json!({}), "{case}");
    }
    let mut told = told(&waiting(&yard));
    told.retain(|told| told != "guard");
    let whole = [
        "turn.start",
        "tool.start one",
        "tool.end one",
        "tool.start two",
        "tool.end two",
        "turn.end",
    ];
    assert_eq!(told, whole, "{case}");
    keeps_none_of(&yard, &[SECRET]);
    drop(held);
}

/// The statement that keeps a request in `table`.
fn request_in(table: &str) -> String {
    format!(
        "INSERT INTO {table} (session_id, turn_index, model, input_tokens, output_tokens,
            cache_read_tokens, cache_write_tokens, created_at, event_id)
         VALUES ('s2', 0, 'SECRET', 107, 19, 33, 0, '2026-01-01T00:00:01.500Z',
            '01234567-89ab-4def-8123-456789abcdef');"
    )
}

/// The database in `home` that `schema` lays out, with a request in it where it takes one.
fn laid_out(home: &Path, schema: &str) -> Connection {
    let store = Store::holding(home, schema);
    let _ = store
        .database
        .execute(&request_in("assistant_usage_events"), []);
    store.database
}

#[test]
fn a_store_that_is_missing_or_no_database_changes_nothing_but_the_requests() {
    goes_on_without("none", |_| ());
    goes_on_without("empty", |home| fs::write(file(home), "").unwrap());
    goes_on_without("no database", |home| {
        fs::write(file(home), "SECRET ".repeat(4096)).unwrap();
    });
    goes_on_without("a folder", |home| fs::create_dir(file(home)).unwrap());
    goes_on_without("cut short", |home| {
        drop(laid_out(home, TABLE));
        let whole = fs::read(file(home)).unwrap();
        fs::write(file(home), &whole[..whole.len() / 2]).unwrap();
    });
}

#[test]
fn a_store_of_another_layout_changes_nothing_but_the_requests() {
    let missing = [
        ("event_id TEXT", "event TEXT"),
        ("turn_index INTEGER, agent_id TEXT,", "turn_index INTEGER,"),
        ("model TEXT NOT NULL,", ""),
        ("cache_read_tokens INTEGER,", ""),
        ("assistant_usage_events", "assistant_usage"),
    ];
    for (other, one) in missing {
        goes_on_without(one, |home| laid_out(home, &but_for(other, one)));
    }
    // The name stands for something the runtime never made.
    let real = "assistant_usage_events";
    for disguise in [
        format!(
            "{} CREATE VIEW {real} AS SELECT * FROM kept; {}",
            but_for(real, "kept"),
            request_in("kept"),
        ),
        format!(
            "CREATE VIRTUAL TABLE {real} USING fts5(id, session_id, turn_index, agent_id,
                parent_tool_call_id, model, input_tokens, output_tokens, cache_read_tokens,
                cache_write_tokens, created_at, event_id);"
        ),
    ] {
        goes_on_without("a disguise", |home| laid_out(home, &disguise));
    }
}

#[test]
fn a_table_that_computes_a_column_it_is_read_by_tells_of_no_request() {
    let columns = [
        ("session_id", "TEXT NOT NULL", "'s2'"),
        ("turn_index", "INTEGER", "0"),
        ("agent_id", "TEXT", "NULL"),
        ("parent_tool_call_id", "TEXT", "NULL"),
        ("model", "TEXT NOT NULL", "'SECRET'"),
        ("input_tokens", "INTEGER", "107"),
        ("output_tokens", "INTEGER", "19"),
        ("cache_read_tokens", "INTEGER", "33"),
        ("cache_write_tokens", "INTEGER", "0"),
        ("created_at", "TEXT", "'2026-01-01T00:00:01.500Z'"),
        ("event_id", "TEXT", "'01234567-89ab-4def-8123-456789abcdef'"),
        ("duration_ms", "INTEGER", "500"),
    ];
    // Each table gives the same row: `one` of its columns as `kept` has it, the others by default.
    let table = |one: &str, kept: &dyn Fn(&str, &str, &str) -> String| {
        let columns = columns.map(|(name, kind, value)| {
            if name == one {
                kept(name, kind, value)
            } else {
                format!("{name} {kind} DEFAULT {value}")
            }
        });
        format!(
            "CREATE TABLE assistant_usage_events (id INTEGER PRIMARY KEY, {});
             INSERT INTO assistant_usage_events DEFAULT VALUES;",
            columns.join(", ")
        )
    };
    let yard = begun();
    let looks = |case: &str, schema: &str| {
        let home = yard.scratch.home().join(case);
        let store = Store::holding(&home, schema);
        let hook = sent(&CLI.begins(&yard, "s2", case, LIST), 2, 0);
        let output = run_under(&yard, &hook, &[("COPILOT_HOME", home.to_str().unwrap())]);
        assert_eq!(answered(&output), json!({}));
        drop(store);
    };
    for (name, ..) in columns {
        for how in ["VIRTUAL", "STORED"] {
            let computed = |name: &str, kind: &str, value: &str| {
                format!(
                    "words_{name} DEFAULT {value},
                     {name} {kind} GENERATED ALWAYS AS (words_{name}) {how}"
                )
            };
            looks(&format!("{name}-{how}"), &table(name, &computed));
            assert_eq!(tokens(&yard), Vec::<Value>::new(), "{name} {how}");
        }
    }
    keeps_none_of(&yard, &[SECRET]);
    looks("whole", &table("none", &|_, _, _| String::new()));
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 19)]);
}

#[test]
fn a_store_another_holds_for_itself_is_not_waited_for() {
    for mode in ["WAL", "DELETE"] {
        goes_on_without(mode, |home| {
            let database = laid_out(home, TABLE);
            let holds = format!(
                "PRAGMA journal_mode = {mode}; PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;
                 INSERT INTO assistant_usage_events (session_id, model) VALUES ('s3', 'SECRET');"
            );
            database.execute_batch(&holds).unwrap();
            database
        });
    }
}

#[test]
fn a_store_that_takes_too_long_to_read_is_given_up_on() {
    goes_on_without("huge", |home| {
        let store = Store::holding(home, TABLE);
        // Each id is given twice with no index over them, so each second one is sought among all rows.
        for at in ["never", "2026-01-01T00:00:01.500Z"] {
            let many = "WITH RECURSIVE each(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM each
                    WHERE n < 30000)
                INSERT INTO assistant_usage_events (session_id, turn_index, model, created_at, event_id)
                SELECT 's2', 0, 'SECRET', ?1, printf('%08x-89ab-4def-8123-456789abcdef', n) FROM each";
            store.database.execute(many, [at]).unwrap();
        }
        store.made(0, &moment(2, 0), [107, 33, 0, 19]);
        store
    });
}

#[cfg(unix)]
#[test]
fn a_store_that_is_a_link_a_pipe_or_not_the_person_s_to_read_is_not_opened() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::process::Command;

    goes_on_without("a link", |home| {
        let away = home.join("away");
        let database = laid_out(&away, TABLE);
        symlink(file(&away), file(home)).unwrap();
        database
    });
    // To open a pipe that no one writes to would wait for one who does.
    goes_on_without("a pipe", |home| {
        let made = Command::new("mkfifo").arg(file(home)).status();
        assert!(made.unwrap().success());
    });
    goes_on_without("unreadable", |home| {
        let database = laid_out(home, TABLE);
        let none = fs::Permissions::from_mode(0o000);
        fs::set_permissions(file(home), none).unwrap();
        // Whoever may read every file, as root does, reads this one too.
        if fs::File::open(file(home)).is_ok() {
            let deletes = "DELETE FROM assistant_usage_events";
            database.execute(deletes, []).unwrap();
        }
        database
    });
}

#[test]
fn a_request_beside_a_refused_call_is_told_of_and_the_call_is_refused_all_the_same() {
    let yard = refusing(begun());
    let store = Store::new(&yard);
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    let begins = sent(&CLI.begins(&yard, "s2", "one", COMMIT), 3, 0);
    let words = refusal(&reply_within(&yard, &begins, SOON));
    assert!(words.contains("spec-and-code-in-one-commit"), "{words}");
    let events = waiting(&yard);
    assert_eq!(told(&events)[..2], ["turn.start", "request"]);
    assert_eq!(requests(&events)[0]["tokens"], spent(74, 33, 0, 19));
}

/// What the folder `yard`'s store lies in holds.
fn held(yard: &Yard) -> std::collections::BTreeMap<String, Vec<u8>> {
    snapshot(&home(yard))
}

#[test]
fn reading_the_store_changes_nothing_of_it_while_the_runtime_holds_it_and_once_it_is_gone() {
    let yard = begun();
    let store = Store::new(&yard);
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    let before = held(&yard);
    assert_eq!(
        before.len(),
        3,
        "the database, its log and that log's index"
    );
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 3, 0)]);
    assert_eq!(tokens(&yard).len(), 1);
    assert!(held(&yard) == before, "the store changed");
    // The runtime that ends folds its log into the database, and a reader must not bring one back.
    store.made(0, &moment(3, 0), [200, 0, 0, 6]);
    drop(store);
    let before = held(&yard);
    assert_eq!(before.len(), 1);
    stops(&yard, 4);
    assert!(held(&yard) == before, "the store changed");
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 19), spent(200, 0, 0, 6)]);
}

#[test]
fn a_store_whose_runtime_was_killed_is_read_with_the_log_it_left_and_changed_in_nothing() {
    let yard = begun();
    let store = Store::in_home(&yard.scratch.home().join("alive"));
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    let left = home(&yard);
    fs::create_dir_all(&left).unwrap();
    for file in [
        "session-store.db",
        "session-store.db-wal",
        "session-store.db-shm",
    ] {
        fs::copy(
            yard.scratch.home().join("alive").join(file),
            left.join(file),
        )
        .unwrap();
    }
    let before = held(&yard);
    stops(&yard, 3);
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 19)]);
    assert!(held(&yard) == before, "the store changed");
}

#[test]
fn a_row_the_runtime_has_yet_to_commit_is_told_of_once_it_is() {
    let yard = begun();
    let store = Store::new(&yard);
    store.database.execute_batch("BEGIN IMMEDIATE").unwrap();
    store.made(0, &moment(2, 0), [107, 33, 0, 19]);
    all(&yard, &[sent(&CLI.begins(&yard, "s2", "one", LIST), 3, 0)]);
    assert_eq!(tokens(&yard), Vec::<Value>::new());
    store.database.execute_batch("COMMIT").unwrap();
    stops(&yard, 4);
    assert_eq!(tokens(&yard), [spent(74, 33, 0, 19)]);
}

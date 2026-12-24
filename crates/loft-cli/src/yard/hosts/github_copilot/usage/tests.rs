//! What is read of a database that nobody has open is taken only where it is the same once it was read:
//! each change comes while the query runs, which stands for a runtime that starts just then. One that a
//! program writes to is read as it was when its table was looked at. What a session holds from before costs
//! each read little, counted in SQLite's own steps: a clock would count the machine's speed.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use loft_ports::clock::{Clock as _, SystemClock};
use rusqlite::Connection;

use super::{Cursor, STORE, Store, Turns, Wanted, found, known};

fn clock() -> SystemClock {
    SystemClock::default().passing_if(true)
}

/// A Copilot home of its own, removed with it, whose database holds one row and is closed.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let home = std::env::temp_dir().join(format!("copilot-home-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&home).unwrap();
        let made = "CREATE TABLE kept (words TEXT); INSERT INTO kept VALUES ('one');";
        let database = Connection::open(home.join(STORE)).unwrap();
        database.execute_batch(made).unwrap();
        Self(home)
    }

    /// How many rows are read of the database, where they are taken, while `changes` is made to it once
    /// they were counted.
    fn reads(&self, changes: impl FnOnce(&Path)) -> Option<i64> {
        let store = Store::of(&self.0).unwrap();
        assert!(!store.in_use, "a program has it open");
        let mut counted = None;
        let taken = store.read(clock(), |database| {
            let rows = database.query_row("SELECT count(*) FROM kept", [], |row| row.get(0))?;
            counted = Some(rows);
            changes(&self.0.join(STORE));
            Ok(rows)
        });
        assert_eq!(counted, Some(1), "the query ran");
        taken
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Gives the file at `path` a time of its last write that is `earlier` than the one it has, and `more`
/// bytes.
fn writes(path: &Path, earlier: Duration, more: u64) {
    let file = File::options().write(true).open(path).unwrap();
    let before = file.metadata().unwrap();
    let written = before.modified().unwrap();
    file.set_len(before.len() + more).unwrap();
    file.set_modified(written - earlier).unwrap();
    let after = file.metadata().unwrap();
    assert_eq!(after.len(), before.len() + more);
    assert_eq!(after.modified().unwrap(), written - earlier);
}

#[test]
fn a_closed_database_nobody_changes_while_it_is_read_is_taken() {
    assert_eq!(Home::new().reads(|_| ()), Some(1));
}

#[test]
fn a_closed_database_that_grows_while_it_is_read_is_not_taken_though_its_time_stands() {
    let grows = |path: &Path| writes(path, Duration::ZERO, 4096);
    assert_eq!(Home::new().reads(grows), None);
}

#[test]
fn a_closed_database_written_to_while_it_is_read_is_not_taken_though_its_size_stands() {
    let changes = |path: &Path| writes(path, Duration::from_secs(60), 0);
    assert_eq!(Home::new().reads(changes), None);
}

#[test]
fn a_closed_database_that_is_opened_while_it_is_read_is_not_taken() {
    for log in ["-wal", "-journal"] {
        let opens = |path: &Path| {
            fs::write(path.with_file_name(format!("{STORE}{log}")), "").unwrap();
        };
        assert_eq!(Home::new().reads(opens), None, "{log}");
    }
}

// Windows renames no file that is open.
#[cfg(unix)]
#[test]
fn a_closed_database_that_goes_while_it_is_read_is_not_taken() {
    let goes = |path: &Path| fs::rename(path, path.with_extension("old")).unwrap();
    assert_eq!(Home::new().reads(goes), None);
}

/// Makes the table of requests anew, whose model and what other columns it has are `model`.
fn table(model: &str) -> String {
    format!(
        "DROP TABLE IF EXISTS assistant_usage_events;
         CREATE TABLE assistant_usage_events (id INTEGER PRIMARY KEY, session_id, turn_index,
            agent_id, parent_tool_call_id, created_at, event_id, input_tokens, output_tokens,
            cache_read_tokens, cache_write_tokens, {model});"
    )
}

#[test]
fn a_table_that_changes_once_it_was_looked_at_is_read_as_it_was_then() {
    let home = Home::new();
    let writer = Connection::open(home.0.join(STORE)).unwrap();
    writer.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
    writer
        .execute_batch(&table("model TEXT DEFAULT 'one'"))
        .unwrap();
    let add = "INSERT INTO assistant_usage_events (session_id) VALUES ('s2');";
    writer.execute_batch(add).unwrap();
    let computed = "words TEXT DEFAULT 'SECRET', model TEXT GENERATED ALWAYS AS (words)";
    let read = |reader: &Connection| {
        let Some(state) = known(reader)? else {
            return Ok(None);
        };
        writer.execute_batch(&table(computed))?;
        writer.execute_batch(add)?;
        let model = "SELECT model FROM main.assistant_usage_events";
        state.query_row(model, [], |row| row.get(0)).map(Some)
    };
    let store = || Store::of(&home.0).unwrap();
    assert!(store().in_use);
    assert_eq!(store().read(clock(), read), Some(Some("one".to_owned())));
    assert_eq!(
        store().read(clock(), read),
        Some(None),
        "the model is computed now"
    );
}

/// A session with twenty requests per earlier turn and one in the turn under way.
fn history(database: &Connection, old: u64) {
    let made = table("model, duration_ms");
    database.execute_batch(&made).unwrap();
    let keeps = format!(
        "CREATE INDEX of_session ON assistant_usage_events (session_id, id);
         CREATE UNIQUE INDEX once ON assistant_usage_events (session_id, event_id);
         WITH RECURSIVE each(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM each WHERE n < {old})
         INSERT INTO assistant_usage_events (session_id, turn_index, model, input_tokens, output_tokens,
            duration_ms, created_at, event_id)
         SELECT 's2', n / 20, 'fixture-model', 100, 1, 500,
            iif(n < {old}, '2025-12-31T00:00:00.000Z', '2026-01-01T00:00:02.000Z'),
            printf('%08x-89ab-4def-8123-456789abcdef', n) FROM each;"
    );
    database.execute_batch(&keeps).unwrap();
}

/// How many requests of earlier turns the session holds, twenty in each turn.
const OLD: u64 = 20_000;

/// The most steps SQLite may take over each of them, in all that a read asks of them together. To ask of
/// each how its time is written, or whether its values are of the kinds they should be, takes more.
const STEPS_EACH: u64 = 24;

#[test]
fn the_requests_of_earlier_turns_cost_a_read_few_steps_each() {
    let mut database = Connection::open_in_memory().unwrap();
    history(&database, OLD);
    let steps = Arc::new(AtomicU64::new(0));
    let taken = Arc::clone(&steps);
    let counts = move || {
        taken.fetch_add(1, Ordering::Relaxed);
        false
    };
    database.progress_handler(1, Some(counts)).unwrap();
    // No request of the turn is known, so its number has to be found among those of all the others.
    let wanted = Wanted {
        turns: Turns::first("2026-01-01T00:00:00.000Z", true),
        after: Cursor::default(),
    };
    let found = found(&database, "s2", &wanted, "2026-01-01T00:00:03.000Z").unwrap();
    assert_eq!(found.turn, i64::try_from(OLD / 20).ok());
    assert_eq!(found.rows.len(), 1);
    let steps = steps.load(Ordering::Relaxed);
    assert!(steps > 0, "none was counted");
    assert!(steps <= STEPS_EACH * OLD, "{steps}");
}

#[test]
fn the_store_gives_no_request_at_the_deadline_and_the_request_just_before_it() {
    let home = Home::new();
    let writer = Connection::open(home.0.join(STORE)).unwrap();
    // Enough history for SQLite to check the clock while it finds the turn.
    history(&writer, 500);
    drop(writer);
    let store = Store::of(&home.0).unwrap();
    let wanted = Wanted {
        turns: Turns::first("2026-01-01T00:00:00.000Z", true),
        after: Cursor::default(),
    };
    for millis in [99, 100, 101] {
        let clock = clock();
        clock.wait(Duration::from_secs(1));
        let read = store.read(clock.clone(), |database| {
            clock.wait(Duration::from_millis(millis));
            let result = found(database, "s2", &wanted, "2026-01-01T00:00:03.000Z");
            if millis >= 100 {
                assert_eq!(
                    result
                        .as_ref()
                        .err()
                        .and_then(rusqlite::Error::sqlite_error_code),
                    Some(rusqlite::ErrorCode::OperationInterrupted),
                    "{millis} ms"
                );
            }
            result
        });
        if millis == 99 {
            let rows = read.unwrap().rows;
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].request.as_ref().unwrap().counters.output, Some(1));
        } else {
            assert!(read.is_none(), "{millis} ms");
        }
    }
}

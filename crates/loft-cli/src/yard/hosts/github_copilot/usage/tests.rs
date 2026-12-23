//! What is read of a database that nobody has open is taken only where it is the same once it was read:
//! each change comes while the query runs, which stands for a runtime that starts just then.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use super::{STORE, Store};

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
        let taken = store.read(|database| {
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

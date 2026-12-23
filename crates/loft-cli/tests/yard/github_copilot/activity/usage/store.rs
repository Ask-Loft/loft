//! The database a Copilot runtime keeps in its home, made up: its layout is the one Copilot CLI 1.0.129
//! was seen to write, with private words in every column and table that is none of Loft's business.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::types::Value as Sql;

use super::super::super::native::moment;
use crate::common::yard::Yard;
use crate::yard::grok_build::SECRET;

/// The table the runtime keeps a row in for each request, with no index over the ids of its events.
pub const TABLE: &str = "
    CREATE TABLE assistant_usage_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id TEXT NOT NULL REFERENCES sessions(id),
        turn_index INTEGER, agent_id TEXT, parent_tool_call_id TEXT,
        model TEXT NOT NULL, copilot_usage_model TEXT,
        input_tokens INTEGER, output_tokens INTEGER,
        cache_read_tokens INTEGER, cache_write_tokens INTEGER, reasoning_tokens INTEGER,
        total_nano_aiu INTEGER, request_multiplier REAL, duration_ms INTEGER,
        time_to_first_token_ms INTEGER, output_ttft_ms REAL, inter_token_latency_ms INTEGER,
        initiator TEXT, api_endpoint TEXT, reasoning_effort TEXT, finish_reason TEXT,
        content_filter_triggered INTEGER, token_details_json TEXT,
        created_at TEXT DEFAULT (datetime('now')), event_id TEXT
    );
    CREATE INDEX of_session ON assistant_usage_events(session_id, id);";

/// The table's layout with `one` in place of `other`.
pub fn but_for(other: &str, one: &str) -> String {
    assert!(TABLE.contains(other), "{other}");
    TABLE.replace(other, one)
}

/// The index by which a session holds an event's id once.
const ONCE: &str = "CREATE UNIQUE INDEX once ON assistant_usage_events(session_id, event_id);";

/// The runtime's other tables, which hold what was said.
const OTHERS: &str = "
    CREATE TABLE sessions (id TEXT PRIMARY KEY, summary TEXT);
    CREATE TABLE turns (session_id TEXT, turn_index INTEGER, user_message TEXT, timestamp TEXT);
    INSERT INTO sessions VALUES ('s2', 'SECRET summary');
    INSERT INTO turns VALUES ('s2', 0, 'SECRET words', '2026-01-01T00:00:01.000Z');";

/// The model of a request, unless a test names another.
pub const MODEL: &str = "fixture-model";

/// An id the runtime gives a request, whose letters may be written small or as capitals.
pub const ID: &str = "abcdef01-89ab-4def-8123-456789abcdef";

/// The database, held open to be written as the runtime holds it while it works.
pub struct Store {
    pub database: Connection,
}

/// The home Copilot has where nothing names another.
pub fn home(yard: &Yard) -> PathBuf {
    yard.scratch.home().join(".copilot")
}

/// The database's file in the Copilot home `home`.
pub fn file(home: &Path) -> PathBuf {
    home.join("session-store.db")
}

/// The text `text` as a column holds it.
pub fn text(text: &str) -> Sql {
    Sql::Text(text.to_owned())
}

impl Store {
    /// The database in the home Copilot has by default, as the runtime makes it.
    pub fn new(yard: &Yard) -> Self {
        Self::in_home(&home(yard))
    }

    /// The database in the Copilot home `home`.
    pub fn in_home(home: &Path) -> Self {
        Self::holding(home, &format!("{OTHERS}{TABLE}{ONCE}"))
    }

    /// The database in `home` that `schema` lays out.
    pub fn holding(home: &Path, schema: &str) -> Self {
        fs::create_dir_all(home).unwrap();
        let database = Connection::open(file(home)).unwrap();
        let wal = "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = OFF;";
        database.execute_batch(wal).unwrap();
        database.execute_batch(schema).unwrap();
        Self { database }
    }

    /// Keeps the request the main agent of session `s2` made at `at` in its turn `turn`, whose
    /// `counts` are its input, what of that was read from the cache and written to it, and its output.
    pub fn made(&self, turn: i64, at: &str, counts: [i64; 4]) {
        let [input, read, write, output] = counts.map(Sql::Integer);
        self.row(&[
            ("turn_index", Sql::Integer(turn)),
            ("created_at", text(at)),
            ("input_tokens", input),
            ("cache_read_tokens", read),
            ("cache_write_tokens", write),
            ("output_tokens", output),
        ]);
    }

    /// Keeps a row whose columns hold what `own` says, and else what a request of the first turn of
    /// session `s2` does.
    pub fn row(&self, own: &[(&str, Sql)]) {
        let mut row = vec![
            ("session_id", text("s2")),
            ("turn_index", Sql::Integer(0)),
            ("model", text(MODEL)),
            ("input_tokens", Sql::Integer(107)),
            ("cache_read_tokens", Sql::Integer(33)),
            ("cache_write_tokens", Sql::Integer(0)),
            ("output_tokens", Sql::Integer(19)),
            ("reasoning_tokens", Sql::Integer(4)),
            ("created_at", text(&moment(1, 500))),
            ("event_id", text(&uuid::Uuid::new_v4().to_string())),
        ];
        for private in ["copilot_usage_model", "api_endpoint", "token_details_json"] {
            row.push((private, text(SECRET)));
        }
        for (name, value) in own {
            row.retain(|(column, _)| column != name);
            row.push((name, value.clone()));
        }
        let (names, values): (Vec<&str>, Vec<Sql>) = row.into_iter().unzip();
        let places = vec!["?"; names.len()].join(", ");
        let names = names.join(", ");
        let insert = format!("INSERT INTO assistant_usage_events ({names}) VALUES ({places})");
        let values = rusqlite::params_from_iter(values);
        assert_eq!(self.database.execute(&insert, values).unwrap(), 1);
    }
}

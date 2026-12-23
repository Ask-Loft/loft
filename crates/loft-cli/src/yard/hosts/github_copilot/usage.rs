//! The model requests that some local Copilot runtimes keep the token counts of, in a database in
//! Copilot's home. No hook tells of a request, so each hook looks there for those of the turn under way.
//!
//! The database is the runtime's own and its layout is no contract, so nothing of it is trusted: it is
//! opened to be read alone and never waited for, one table is read by its columns' names, and of a row
//! only its ids, its model, its time and its counts. What cannot be read tells of no request, and why
//! reaches no one: an error may quote what it met.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags, named_params};

use super::hook::second;
use crate::machine::environment::directory;
use crate::percent;
use crate::yard::hosts::native::report::is_name;
use crate::yard::hosts::native::{Request, left, within};
use crate::yard::hosts::translator::Counters;

/// The variable that names Copilot's home, and that home in the person's own where it names none.
const HOME: &str = "COPILOT_HOME";
const DEFAULT_HOME: &str = ".copilot";

/// The database, in Copilot's home.
const STORE: &str = "session-store.db";

/// The longest a hook reads the database: a host's time for a hook is also the guards'.
const READ_WITHIN: Duration = Duration::from_millis(100);

/// How many instructions of a query run between two looks at the clock.
const STEPS: i32 = 1000;

/// The most a count can be: the page counts in numbers that hold no more exactly.
const MOST: u64 = (1 << 53) - 1;

/// Whether the name stands for a table of rows, which has pages of its own, and for no view and no
/// virtual table, whose rows any program could make.
const IS_TABLE: &str = "SELECT count(*) = 1 FROM main.sqlite_schema
    WHERE name = 'assistant_usage_events' AND type = 'table' AND rootpage > 0";

/// The requests of a session's main agent in the turn whose prompt came at `:since`, in the order they
/// were kept: those of the runtime's turn `:turn` where it is known, or else of every turn that made none
/// by then. An id that a row before it gave names that row's request. A length is asked for before what
/// may be long is read, and an id is compared to the letter however the table would compare it.
const REQUESTS: &str = "SELECT id, turn_index, created_at, model, event_id,
        input_tokens, cache_read_tokens, cache_write_tokens, output_tokens
    FROM main.assistant_usage_events AS made
    WHERE session_id = :session COLLATE BINARY AND id > :after
        AND agent_id IS NULL AND parent_tool_call_id IS NULL
        AND typeof(turn_index) = 'integer'
        AND CASE WHEN :turn IS NULL THEN turn_index > (
            SELECT coalesce(max(turn_index), -1) FROM main.assistant_usage_events
            WHERE session_id = :session COLLATE BINARY AND typeof(turn_index) = 'integer'
                AND typeof(created_at) = 'text' AND octet_length(created_at) = 24
                AND created_at <= :since
        ) ELSE turn_index = :turn END
        AND typeof(created_at) = 'text' AND octet_length(created_at) = 24 AND created_at > :since
        AND typeof(model) = 'text' AND octet_length(model) BETWEEN 1 AND 128
        AND typeof(event_id) = 'text' AND octet_length(event_id) = 36
        AND NOT EXISTS (
            SELECT 1 FROM main.assistant_usage_events AS before
            WHERE before.session_id = :session COLLATE BINARY AND before.event_id = made.event_id
                AND before.id < made.id
        )
    ORDER BY id LIMIT 256";

/// Which requests a hook looks for.
#[derive(Debug)]
pub struct Wanted {
    /// The time of the prompt that began the turn under way, which names it.
    pub since: String,
    /// The runtime's number of that turn, once a request told it.
    pub turn: Option<i64>,
    /// The last row taken in.
    pub after: i64,
}

/// A row of the turn under way.
pub struct Row {
    pub id: i64,
    /// The runtime's number of the turn.
    pub turn: i64,
    /// The request it tells of: none where its counts say nothing or cannot be.
    pub request: Option<Request>,
}

/// The rows the runtime kept of the main agent's requests in `session` that are `wanted`, up to the time
/// `until`, all of one turn: none where the turn under way cannot be told from another, and none where
/// the database is missing, busy or not as it is known.
pub fn read(session: &str, wanted: &Wanted, until: &str) -> Vec<Row> {
    let mut rows = directory(HOME, DEFAULT_HOME)
        .and_then(|home| Store::of(&home))
        .and_then(|store| store.read(|database| rows(database, session, wanted, until)))
        .unwrap_or_default();
    if rows.windows(2).any(|two| two[0].turn != two[1].turn) {
        rows.clear();
    }
    rows
}

/// The database as it lies on the disk.
#[derive(PartialEq)]
struct Store {
    path: PathBuf,
    size: u64,
    /// When it was last written to, as the file system keeps it: no reading of the clock.
    written: Duration,
    /// Whether what was written last lies in a log or a journal beside it, as while a program has it open.
    in_use: bool,
}

impl Store {
    /// The database in the Copilot home `home`, where one lies there.
    fn of(home: &Path) -> Option<Self> {
        let home = home.canonicalize().ok()?;
        let beside = |end: &str| {
            let name = home.join(format!("{STORE}{end}"));
            !matches!(name.try_exists(), Ok(false))
        };
        let path = home.join(STORE);
        let file = path.symlink_metadata().ok()?;
        // A link could lead anywhere, and to open a pipe may wait for whoever writes to it.
        file.is_file().then_some(Self {
            path,
            size: file.len(),
            written: file.modified().ok()?.duration_since(UNIX_EPOCH).ok()?,
            in_use: beside("-wal") || beside("-journal"),
        })
    }

    /// What `query` reads of the database, which it leaves as it is. One in use is read beside whoever
    /// writes to it, by the index they keep of the log. To read one that is not SQLite would make that
    /// log anew, so it is read as a file nobody changes, and taken only if nobody did.
    fn read<T>(&self, query: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
        let how = if self.in_use {
            "readonly_shm=1"
        } else {
            "immutable=1"
        };
        let path = percent::encode(self.path.to_str()?);
        let database = open(&format!("file:{path}?{how}")).ok()?;
        let read = query(&database).ok()?;
        let stands = || self.path.parent().and_then(Self::of).as_ref() == Some(self);
        (self.in_use || stands()).then_some(read)
    }
}

/// The database at `uri`, open to be read alone, never waited for and given up on in time.
fn open(uri: &str) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let mut database = Connection::open_with_flags(uri, flags)?;
    database.busy_timeout(Duration::ZERO)?;
    database.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    let until = within(READ_WITHIN);
    database.progress_handler(STEPS, Some(move || left(until).is_zero()))?;
    Ok(database)
}

fn rows(
    database: &Connection,
    session: &str,
    wanted: &Wanted,
    until: &str,
) -> rusqlite::Result<Vec<Row>> {
    let mut rows = Vec::new();
    if !database.query_row(IS_TABLE, [], |row| row.get(0))? {
        return Ok(rows);
    }
    let mut statement = database.prepare(REQUESTS)?;
    let mut found = statement.query(named_params! {
        ":session": session, ":after": wanted.after, ":turn": wanted.turn, ":since": wanted.since,
    })?;
    while let Some(row) = found.next()? {
        let at = row.get_ref("created_at")?.as_str()?;
        let Some(second) = second(at) else {
            continue;
        };
        // Whatever follows waits for a later hook too, so that no row is passed over.
        if at > until {
            break;
        }
        let model = row.get_ref("model")?.as_str()?;
        let id = row.get_ref("event_id")?.as_str()?;
        if !is_name(model) || uuid::Uuid::parse_str(id).is_err() {
            continue;
        }
        rows.push(Row {
            id: row.get("id")?,
            turn: row.get("turn_index")?,
            request: counters(row).map(|counters| Request {
                at: second,
                model: model.to_owned(),
                counters,
            }),
        });
    }
    Ok(rows)
}

/// A request's counters by what the runtime counted: its whole input, what of that was read from the
/// cache and written to it, and its output, which holds its reasoning. The input that is told of is
/// what no cache held, which only all three tell. None where one is no count, where more of the input was
/// cached than there was, or where neither input nor output was counted.
fn counters(row: &rusqlite::Row) -> Option<Counters> {
    // A column with no count in it says so, and one that holds anything but a count is no column to read.
    let count = |name: &str| match row.get::<_, Option<i64>>(name).ok()? {
        Some(count) => u64::try_from(count)
            .ok()
            .filter(|count| *count <= MOST)
            .map(Some),
        None => Some(None),
    };
    let (input, output) = (count("input_tokens")?, count("output_tokens")?);
    input.or(output)?;
    let (cache_read, cache_write) = (count("cache_read_tokens")?, count("cache_write_tokens")?);
    let cached = cache_read.unwrap_or(0) + cache_write.unwrap_or(0);
    let known = cache_read.is_some() && cache_write.is_some();
    let fresh = input.map(|input| input.checked_sub(cached).ok_or(()));
    Some(Counters {
        input: fresh.transpose().ok()?.filter(|_| known),
        cache_read,
        cache_write,
        output,
    })
}

#[cfg(test)]
mod tests;

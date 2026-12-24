//! The model requests that some local Copilot runtimes keep the token counts of, in a database in
//! Copilot's home. No hook tells of a request, so each hook looks there for those of the turn under way.
//!
//! The database is the runtime's own and its layout is no contract, so nothing of it is trusted: it is
//! opened to be read alone and never waited for, one table is read by its columns' names, and of a row
//! only its ids, its model, its time, how long it took and its counts. What cannot be read tells of no
//! request, and why reaches no one: an error may quote what it met.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use loft_ports::clock::{Clock as _, SystemClock};
use rusqlite::config::DbConfig;
use rusqlite::{
    Connection, OpenFlags, OptionalExtension as _, Statement, Transaction, named_params,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use yardlog::Time;

use super::HOST;
use super::hook::second;
use super::turns::Turns;
use crate::machine::environment::directory;
use crate::percent;
use crate::yard::hosts::native::report::is_name;
use crate::yard::hosts::native::{MOST, Request, request_id};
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

/// The most requests one hook takes in: fewer than the events that may wait for a page server, the oldest
/// of which more would push out. The rest wait for the turn's next hook, and those that not even its last
/// one reached are never told of.
const AT_ONCE: usize = 900;

/// The columns that are read, beside [`TOOK`].
const COLUMNS: [&str; 12] = [
    "id",
    "session_id",
    "turn_index",
    "agent_id",
    "parent_tool_call_id",
    "model",
    "created_at",
    "event_id",
    "input_tokens",
    "cache_read_tokens",
    "cache_write_tokens",
    "output_tokens",
];

/// The column that tells how long a request took, in milliseconds: not every table has it.
const TOOK: &str = "duration_ms";

/// When a request of the main agent began, by when it was kept and how long it took: when it was kept, where
/// the time it took is none, and for a subagent, which may be at work since before the turn it is kept in.
/// One that took more than a year is held to have taken one, which began before any prompt it could be of.
const BEGAN: &str = "coalesce(
        CASE WHEN agent_id IS NULL AND parent_tool_call_id IS NULL
            AND typeof(duration_ms) = 'integer' AND duration_ms >= 0
        THEN strftime('%Y-%m-%dT%H:%M:%fZ', created_at,
            format('-%.3f seconds', min(duration_ms, 31536000000) / 1000.0))
        END, created_at)";

/// Whether the name stands for a table of rows, which has pages of its own, and for no view and no
/// virtual table, whose rows any program could make, and whether the table keeps each of [`COLUMNS`],
/// and [`TOOK`] where it has it, as it was written: one computed from another could hold what that one does.
fn is_known() -> String {
    let (names, count) = (COLUMNS.join("', '"), COLUMNS.len());
    format!(
        "SELECT (
            SELECT count(*) = 1 FROM main.sqlite_schema
            WHERE name = 'assistant_usage_events' AND type = 'table' AND rootpage > 0
        ) AND (
            SELECT count(*) = {count} FROM pragma_table_xinfo('assistant_usage_events', 'main')
            WHERE hidden = 0 AND name IN ('{names}')
        ) AND NOT EXISTS (
            SELECT 1 FROM pragma_table_xinfo('assistant_usage_events', 'main')
            WHERE hidden <> 0 AND name = '{TOOK}' COLLATE NOCASE
        )"
    )
}

/// `query` over the rows of a session, by the name `timed`, which has [`COLUMNS`] and beside them, as
/// `began`, when each request [`BEGAN`], where the table tells how long it `took`, and, as `tells`, whether
/// the row tells its turn and its time. No other row may count, and a long session holds many that a turn
/// or a time rules out for far less: a query asks for `tells` once it asked for those, and SQLite, which may
/// ask for a term of its own choice first, takes one `CASE` whole. A length is asked for before what may be
/// long is read, and an id is compared to the letter however the table would compare it.
fn of_session(query: &str, took: bool) -> String {
    let columns = COLUMNS.join(", ");
    let began = if took { BEGAN } else { "created_at" };
    format!(
        "WITH timed AS NOT MATERIALIZED (
            SELECT {columns}, {began} AS began,
                CASE WHEN typeof(id) = 'integer' AND typeof(turn_index) = 'integer'
                    AND typeof(created_at) = 'text' AND octet_length(created_at) = 24
                    AND created_at GLOB '{TIME}' THEN 1 END AS tells
            FROM main.assistant_usage_events WHERE session_id = :session COLLATE BINARY
        ) {query}"
    )
}

/// How the runtime writes a time.
const TIME: &str = "[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\
    T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z";

/// The runtime's turns in which the main agent made a request after `:from` and by `:until`, the latest
/// first, each with whether it made one before `:since`. A request was made before a time where it was
/// kept by then or is known to have begun before. That it began later proves nothing: the runtime may
/// count from its answer's start.
const TURNS: &str = "SELECT turn_index, max(created_at <= :since OR began < :since) FROM timed
    WHERE octet_length(created_at) = 24 AND created_at > :from AND created_at <= :until
        AND agent_id IS NULL AND parent_tool_call_id IS NULL AND tells AND turn_index >= 0
    GROUP BY turn_index ORDER BY turn_index DESC LIMIT :most";

/// The latest of the runtime's turns from `:least` on in which any agent made a request before `:from`.
const BEFORE: &str = "SELECT max(turn_index) FROM timed
    WHERE turn_index >= :least AND tells AND (created_at <= :from OR began < :from)";

/// The requests of the main agent in the runtime's turn `:turn` made after `:since`, in the order they
/// were kept. An id that a row before it gave names that row's request, also where it is written in
/// capitals.
const REQUESTS: &str = "SELECT id, created_at, model, event_id,
        input_tokens, cache_read_tokens, cache_write_tokens, output_tokens
    FROM timed AS made
    WHERE id > :after AND turn_index = :turn AND tells
        AND agent_id IS NULL AND parent_tool_call_id IS NULL
        AND NOT (created_at <= :since OR began < :since)
        AND typeof(model) = 'text' AND octet_length(model) BETWEEN 1 AND 128
        AND typeof(event_id) = 'text' AND octet_length(event_id) = 36
        AND NOT EXISTS (
            SELECT 1 FROM main.assistant_usage_events AS before
            WHERE before.session_id = :session COLLATE BINARY AND before.id < made.id
                AND before.event_id IN (made.event_id, lower(made.event_id), upper(made.event_id))
        )
    ORDER BY id";

/// The last request taken in, by its row and by the id its event has: another database may give the row's
/// number again.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cursor {
    row: i64,
    event: String,
}

/// Which requests a hook looks for: those of the latest of `turns` that came after `after`.
pub struct Wanted {
    pub turns: Turns,
    pub after: Cursor,
}

/// A row of the turn looked for.
pub struct Row {
    pub place: Cursor,
    /// The request it tells of: none where its counts say nothing or cannot be.
    pub request: Option<Request>,
}

/// What a hook found.
#[derive(Default)]
pub struct Found {
    /// How many turns made their first request since the first that the latest is among: none are counted
    /// where the latest is known.
    pub made: u32,
    /// The runtime's number of the turn looked for: none where it cannot be told from another.
    pub turn: Option<i64>,
    pub rows: Vec<Row>,
}

/// The requests of the main agent in `session` that are `wanted`, up to the time `until`: none where the
/// database is missing, busy or not as it is known.
pub fn read(session: &str, wanted: &Wanted, until: &str) -> Found {
    let query = |database: &Connection| found(database, session, wanted, until);
    directory(HOME, DEFAULT_HOME)
        .and_then(|home| Store::of(&home))
        .and_then(|store| store.read(crate::yard::clock().clone(), query))
        .unwrap_or_default()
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
    fn read<T>(
        &self,
        clock: SystemClock,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Option<T> {
        let how = if self.in_use {
            "readonly_shm=1"
        } else {
            "immutable=1"
        };
        let path = percent::encode(self.path.to_str()?);
        let database = open(&format!("file:{path}?{how}"), clock).ok()?;
        let read = query(&database).ok()?;
        let stands = || self.path.parent().and_then(Self::of).as_ref() == Some(self);
        (self.in_use || stands()).then_some(read)
    }
}

/// The database at `uri`, open to be read alone, never waited for and given up on in time.
fn open(uri: &str, clock: SystemClock) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let mut database = Connection::open_with_flags(uri, flags)?;
    database.busy_timeout(Duration::ZERO)?;
    database.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    let until = clock.elapsed() + READ_WITHIN;
    database.progress_handler(STEPS, Some(move || clock.elapsed() >= until))?;
    Ok(database)
}

/// One state of the database, however it is written to meanwhile, in which the table is as it is known:
/// none where it is not.
fn known(database: &Connection) -> rusqlite::Result<Option<Transaction<'_>>> {
    let state = database.unchecked_transaction()?;
    let known: bool = state.query_row(&is_known(), [], |row| row.get(0))?;
    Ok(known.then_some(state))
}

fn found(
    database: &Connection,
    session: &str,
    wanted: &Wanted,
    until: &str,
) -> rusqlite::Result<Found> {
    let Some(state) = known(database)? else {
        return Ok(Found::default());
    };
    let turns = &wanted.turns;
    let took = tells_how_long(&state)?;
    let ask = |query| state.prepare(&of_session(query, took));
    // Of a database that no longer holds the last request, neither its rows nor its turns are known.
    let holds = holds(&state, session, &wanted.after)?;
    let known = turns.turn().filter(|_| holds);
    let made = match known {
        Some(_) => Vec::new(),
        None => made(&mut ask(TURNS)?, &mut ask(BEFORE)?, session, turns, until)?,
    };
    let turn = known.or_else(|| turns.latest(&made));
    let after = if holds { wanted.after.row } else { 0 };
    let rows = match turn {
        Some(turn) => rows(
            &mut ask(REQUESTS)?,
            session,
            (turn, after),
            (turns.since(), until),
        )?,
        None => Vec::new(),
    };
    Ok(Found {
        made: u32::try_from(made.len()).unwrap_or(u32::MAX),
        turn,
        rows,
    })
}

/// Whether the table tells how long a request took.
fn tells_how_long(database: &Connection) -> rusqlite::Result<bool> {
    let has = "SELECT count(*) = 1 FROM pragma_table_xinfo('assistant_usage_events', 'main')
        WHERE name = :took COLLATE NOCASE";
    database.query_row(has, named_params! { ":took": TOOK }, |row| row.get(0))
}

/// Whether the database holds the request at `place` of `session`.
fn holds(database: &Connection, session: &str, place: &Cursor) -> rusqlite::Result<bool> {
    let kept = "SELECT event_id FROM main.assistant_usage_events
        WHERE id = :row AND session_id = :session COLLATE BINARY AND octet_length(event_id) = 36";
    let values = named_params! { ":row": place.row, ":session": session };
    let id = database.query_row(kept, values, |row| Ok(uuid(row)));
    Ok(id.optional()?.flatten().map(|id| event(session, id)) == Some(place.event.clone()))
}

/// The turns of `session` the latest of `turns` may be, and one more where there are more, as the statement
/// `later` of [`TURNS`] gives them: those after each that the one `before` of [`BEFORE`] knows of, which
/// made their first request since.
fn made(
    later: &mut Statement,
    before: &mut Statement,
    session: &str,
    turns: &Turns,
    until: &str,
) -> rusqlite::Result<Vec<(i64, bool)>> {
    let values = named_params! {
        ":session": session, ":from": turns.from(), ":since": turns.since(), ":until": until,
        ":most": i64::from(turns.among()) + 1,
    };
    let made = later.query_map(values, |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut made: Vec<(i64, bool)> = made.collect::<Result<_, _>>()?;
    if let Some((least, _)) = made.last() {
        let values = named_params! {
            ":session": session, ":from": turns.from(), ":least": least,
        };
        let before: Option<i64> = before.query_row(values, |row| row.get(0))?;
        made.retain(|(turn, _)| Some(*turn) > before);
    }
    Ok(made)
}

/// The requests of `session` in the runtime's turn `turn` that lie after the row `after` and were made
/// after the time `since` and by `until`, as the `statement` of [`REQUESTS`] gives them.
fn rows(
    statement: &mut Statement,
    session: &str,
    (turn, after): (i64, i64),
    (since, until): (&str, &str),
) -> rusqlite::Result<Vec<Row>> {
    let mut found = statement.query(named_params! {
        ":session": session, ":after": after, ":turn": turn, ":since": since,
    })?;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    while let Some(row) = found.next()? {
        // One that cannot be read hides none after it.
        let time = text(row, "created_at").and_then(|at| Some((at, second(at)?)));
        let Some((time, at)) = time else {
            continue;
        };
        // Whatever follows waits for a later hook too, so that no row is passed over.
        if rows.len() == AT_ONCE || time > until {
            break;
        }
        let Some(id) = uuid(row).filter(|id| seen.insert(*id)) else {
            continue;
        };
        let place = Cursor {
            row: row.get("id")?,
            event: event(session, id),
        };
        rows.extend(told(row, at, place));
    }
    Ok(rows)
}

/// What `row` holds as text under `name`, where it reads as text.
fn text<'a>(row: &'a rusqlite::Row, name: &str) -> Option<&'a str> {
    row.get_ref(name).ok()?.as_str().ok()
}

fn uuid(row: &rusqlite::Row) -> Option<Uuid> {
    Uuid::parse_str(text(row, "event_id")?).ok()
}

/// The id of the event that tells of the request `id` in `session`, however the runtime writes that.
fn event(session: &str, id: Uuid) -> String {
    request_id(HOST, session, &id.to_string())
}

/// What `row` at `place` tells of a request made at `at`: nothing where it names no model.
fn told(row: &rusqlite::Row, at: Time, place: Cursor) -> Option<Row> {
    let model = text(row, "model").filter(|model| is_name(model))?;
    let request = counters(row).map(|counters| Request {
        id: place.event.clone(),
        at: Some(at),
        model: Some(model.to_owned()),
        counters,
        group: None,
    });
    Some(Row { place, request })
}

/// A request's counters by what the runtime counted, whose output holds its reasoning. None where one is no
/// count, where they contradict each other ([`Counters::uncached`]) or where nothing was counted: the runtime
/// writes a zero for the cache of a request whose model counted none.
fn counters(row: &rusqlite::Row) -> Option<Counters> {
    // A column with no count in it says so, and one that holds anything but a count is no column to read.
    let count = |name: &str| match row.get::<_, Option<i64>>(name).ok()? {
        Some(count) => u64::try_from(count)
            .ok()
            .filter(|count| *count <= MOST)
            .map(Some),
        None => Some(None),
    };
    let counted = Counters {
        input: count("input_tokens")?,
        cache_read: count("cache_read_tokens")?,
        cache_write: count("cache_write_tokens")?,
        output: count("output_tokens")?,
    };
    let cached = [counted.cache_read, counted.cache_write];
    let nothing = counted.input.or(counted.output).is_none()
        && cached.iter().flatten().all(|count| *count == 0);
    counted.uncached().filter(|_| !nothing)
}

#[cfg(test)]
mod tests;

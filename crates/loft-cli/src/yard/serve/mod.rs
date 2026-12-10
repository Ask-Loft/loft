//! `loft yard serve` (the Serve the page, Share one page server and Replace an older page server
//! Features): the page server, one on the machine. A run records its session as heard and its
//! tree as served; where a page server of a newer version, or of this `loft`'s version on the
//! addresses it would listen on, already runs, it leaves it serving and exits; where an older one
//! runs, or one of this version on other addresses, it asks it to stop through
//! `~/.yard/stop.json`, naming its process, and waits for its lock to be freed. Then it takes the
//! lock on `~/.yard/server.lock`, which it holds while it runs, names itself in
//! `~/.yard/server.json` with the addresses of the last page server that served, listens on the
//! loopback interface and on the addresses `--listen` names or, with `--join`, on those of the
//! last page server, gives its port and its own addresses there once it serves, and serves until
//! another one asks it to stop.

mod assets;
mod discovery;
mod events;
mod guard;
mod http;
mod listener;
mod live;
mod logs;
mod routes;
mod stream;
pub(super) mod trees;
pub(super) mod usage;
mod watch;

use std::cmp::Ordering as Compared;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::{io, thread};

use clap::Args;
use loft_ports::clock::Clock as _;
use serde_json::{Value, json};
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::{Home, HomeFile};
use yardlog_store::lock::{self, Locked};

use super::args::{DEFAULT_PORT, host};
use super::commands::protocol;
use super::failure::Failure;
use super::page::{SERVER_LOCK, served, sessions};
use crate::finish::Finished;
use crate::json;
use crate::machine::version::VERSION;
use crate::out::format::Output;
use crate::out::outln;
use crate::yard::{clock, now};
use events::Sessions;
use listener::{Address, Listener, parse_address};

const SCHEMA: &str = "loft-yard-serve/1";

/// The longest a run waits for another page server to stop, or to finish starting.
const WAITING: Duration = Duration::from_secs(10);

/// How often a run looks again while it waits.
const AGAIN: Duration = Duration::from_millis(100);

/// The running page server, which every connection's thread shares.
pub struct Server {
    port: u16,
    token: String,
    home: Home,
    /// How many changes the page server has seen to the files of the Yard Logs it serves.
    changes: AtomicU64,
    /// The latest changes, by their count, and the areas of the page each changed.
    recent: Mutex<VecDeque<(u64, Vec<live::Area>)>>,
    /// Whether it is stopping, for a newer one.
    stopping: AtomicBool,
    /// How many responses it is sending.
    busy: AtomicUsize,
    sessions: Sessions,
    /// What the page server last read of each Yard Log for the list of Yard Logs.
    entries: trees::Entries,
    /// The lock on `~/.yard/server.lock`, held for as long as the page server runs.
    _lock: Locked,
}

/// How many of the latest changes the page server keeps, for a page that falls behind.
const RECENT: usize = 64;

impl Server {
    /// Counts one change, of the areas `areas`.
    fn changed(&self, areas: Vec<live::Area>) {
        let mut recent = self
            .recent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = self.changes.fetch_add(1, Ordering::SeqCst) + 1;
        recent.push_back((count, areas));
        while recent.len() > RECENT {
            recent.pop_front();
        }
    }

    /// The areas changed since the change `seen`, or none where the page server no longer keeps
    /// all of them.
    fn changed_since(&self, seen: u64) -> Option<Vec<live::Area>> {
        let recent = self
            .recent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if recent.front().is_none_or(|(count, _)| *count > seen + 1) {
            return None;
        }
        let mut areas: Vec<live::Area> = recent
            .iter()
            .filter(|(count, _)| *count > seen)
            .flat_map(|(_, areas)| areas.iter().cloned())
            .collect();
        areas.sort();
        areas.dedup();
        Some(areas)
    }
}

/// What a run comes to: another page server runs, or this one serves.
enum Started {
    Running(Value),
    Serving(Listener, Arc<Server>, Value),
}

/// The arguments of `loft yard serve`.
#[derive(Args)]
pub struct ServeArgs {
    /// The agent host; omitted by legacy Claude callers.
    #[arg(long, value_name = "HOST", default_value = yardlog::actor::act::CLAUDE_CODE, value_parser = host)]
    pub host: String,
    /// The port to serve the page on.
    #[arg(long, value_name = "PORT", default_value_t = DEFAULT_PORT)]
    pub port: u16,
    /// An IP address of the machine to serve the page on as well as the loopback interface,
    /// `0.0.0.0` for every address; given once for each address.
    #[arg(long, value_name = "ADDRESS", value_parser = parse_address)]
    pub listen: Vec<Address>,
    /// The session whose mod runs the command, recorded as heard.
    #[arg(long, value_name = "ID")]
    pub session: Option<String>,
    /// A directory of a worktree whose Yard Logs the page server is to serve.
    #[arg(long, value_name = "DIR")]
    pub tree: Option<PathBuf>,
    /// Replace the running page server whatever its version and addresses, as one built anew
    /// from the same version on the same addresses would not otherwise.
    #[arg(long)]
    pub replace: bool,
    /// Join a running page server of this version whatever addresses it listens on, rather than
    /// replace one that listens on other addresses than this command would; where this command
    /// starts a page server, it listens on the addresses the last one served on, not on `--listen`.
    #[arg(long, conflicts_with = "replace")]
    pub join: bool,
    #[command(flatten)]
    pub output: Output,
}

/// Records `events` as the page server records a post of them, by a process that holds the page
/// server's lock, so that none runs meanwhile: each appended to its session's event log, with
/// the session's files rebuilt from that log. Gives what the page server would answer: how many
/// it recorded and skipped, and which it rejected.
fn record_held(home: &Home, events: &[Value]) -> Value {
    let answer = events::Sessions::default().record_events(home, events);
    serde_json::from_slice(&answer.body).unwrap_or(Value::Null)
}

pub fn run(args: &ServeArgs) -> Finished {
    let as_json = args.output.json();
    match start(args) {
        Ok(Started::Running(fields)) => {
            report("running", fields, as_json);
            Finished::success("running")
        }
        Ok(Started::Serving(listener, server, fields)) => {
            report("serving", fields, as_json);
            let following = Arc::clone(&server);
            thread::spawn(move || live::follow(&following));
            listener.serve(clock(), move |connection| {
                routes::handle(&server, connection);
            });
            Failure::one("port", "the page server's socket failed").finish(SCHEMA, as_json)
        }
        Err(failure) => failure.finish(SCHEMA, as_json),
    }
}

fn report(outcome: &str, fields: Value, as_json: bool) {
    if as_json {
        json::print(&json::result(SCHEMA, outcome, fields, Vec::new()));
    } else {
        let verb = if outcome == "serving" {
            "serves"
        } else {
            "already serves"
        };
        outln!(
            "The page server of loft {} {verb} the page at {}",
            fields["version"].as_str().unwrap_or(VERSION),
            fields["url"].as_str().unwrap_or_default()
        );
    }
}

fn address(port: u16) -> String {
    format!("http://127.0.0.1:{port}/")
}

fn start(args: &ServeArgs) -> Result<Started, Failure> {
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    if let Some(session) = &args.session {
        if !is_session_id(session) {
            return Err(Failure::Usage(format!(
                "--session: `{session}` cannot name a session's file"
            )));
        }
        sessions::heard(
            &home,
            &yardlog::actor::identity::session_key(&args.host, session),
            now()?,
        )?;
    }
    if let Some(tree) = &args.tree {
        served::register(&home, tree)?;
    }
    let listen = listener::recorded(&args.listen);
    let lock = match take_over(&home, args, &listen)? {
        Ok(lock) => lock,
        Err(running) => {
            return Ok(Started::Running(json!({
                "port": running.port,
                "url": address(running.port),
                "version": running.version,
            })));
        }
    };
    let last = super::page::last_listen(&home)?;
    let mut recorded = json!({
        "pid": std::process::id(),
        "version": VERSION,
        "formats": protocol::report()["formats"]["reads"].clone(),
        "listen": last,
    });
    home.write(HomeFile::Server, format!("{recorded:#}\n").as_bytes())?;
    let addresses = if args.join {
        last.iter()
            .filter_map(|text| parse_address(text).ok())
            .collect()
    } else {
        args.listen.clone()
    };
    let listener =
        listener::listen(args.port, &addresses).map_err(|error| held(args.port, &error))?;
    super::page::serving(args.port);
    let token = token(&home)?;
    recorded["port"] = json!(args.port);
    recorded["listen"] = json!(listener::recorded(&addresses));
    home.write(HomeFile::Server, format!("{recorded:#}\n").as_bytes())?;
    let named = json!({
        "port": args.port,
        "pid": std::process::id(),
        "version": VERSION,
        "formats": recorded["formats"],
    });
    home.remove(HomeFile::Stop)?;
    let server = Arc::new(Server {
        port: args.port,
        token,
        home,
        changes: AtomicU64::new(0),
        recent: Mutex::new(VecDeque::new()),
        stopping: AtomicBool::new(false),
        busy: AtomicUsize::new(0),
        sessions: Sessions::default(),
        entries: trees::Entries::default(),
        _lock: lock,
    });
    let mut fields = named;
    fields["url"] = json!(address(args.port));
    Ok(Started::Serving(listener, server, fields))
}

/// The error a port that cannot be listened on gives.
fn held(port: u16, error: &io::Error) -> Failure {
    let message = if error.kind() == io::ErrorKind::AddrInUse {
        format!("port {port} is held by another program, not a page server")
    } else {
        format!("port {port} cannot be listened on: {error}")
    };
    Failure::one("port", message)
}

/// The lock on `~/.yard/server.lock`, once no page server holds it: an older one, one of this
/// version that listens on other addresses than `listen` unless `args` joins it, or any one
/// where `args` replaces it, asked to stop and waited for, or none; or the page server of a
/// newer version, or of this version on `listen` or joined, that runs.
fn take_over(
    home: &Home,
    args: &ServeArgs,
    listen: &[String],
) -> Result<Result<Locked, discovery::Running>, Failure> {
    let replace = args.replace;
    let clock = clock();
    let began = clock.elapsed();
    let mut asked = None;
    loop {
        if let Some(running) = discovery::running(home)? {
            let ordered = discovery::against_ours(&running.version);
            let elsewhere = !args.join && ordered == Compared::Equal && running.listen != listen;
            if !replace && !elsewhere && ordered != Compared::Less {
                return Ok(Err(running));
            }
            // Another `loft yard serve` may take the lock between the one asked stopping and this
            // one taking it, and removes the request once it serves; that page server is asked
            // in turn, unless it is one to leave serving.
            let unasked = asked
                .as_ref()
                .is_none_or(|before: &discovery::Running| before.pid != running.pid)
                || home.read(HomeFile::Stop)?.is_none();
            if unasked {
                discovery::request_stop(home, replace || elsewhere, running.pid)?;
            }
            asked = Some(running);
        } else if let Some(locked) = lock::try_lock(&home.dir().join(SERVER_LOCK))? {
            return Ok(Ok(locked));
        }
        if clock.elapsed().saturating_sub(began) >= WAITING {
            return Err(did_not_stop(asked.as_ref()));
        }
        clock.wait(AGAIN);
    }
}

/// The error of a page server that did not give up its lock when asked: one built before
/// `--replace` stops only for a newer version.
fn did_not_stop(running: Option<&discovery::Running>) -> Failure {
    let Some(running) = running else {
        return Failure::one(
            "stop",
            "another page server holds `~/.yard/server.lock` and did not give it up",
        );
    };
    let process = running
        .pid
        .map_or_else(String::new, |pid| format!(", process {pid},"));
    Failure::one(
        "stop",
        format!(
            "the page server of loft {}{process} was asked to stop and did not give up \
             `~/.yard/server.lock`; a page server older than `--replace` stops only for a newer \
             version: stop that process, then serve again",
            running.version
        ),
    )
}

/// The control token in `~/.yard/token`, made where there is none.
fn token(home: &Home) -> Result<String, Failure> {
    if let Some(bytes) = home.read(HomeFile::Token)? {
        let token = String::from_utf8_lossy(&bytes).trim().to_owned();
        if !token.is_empty() {
            return Ok(token);
        }
    }
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    home.write(HomeFile::Token, token.as_bytes())?;
    Ok(token)
}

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
mod lifecycle;
mod listener;
pub use lifecycle::{
    START_SCHEMA, STOP_SCHEMA, StartArgs, Startup, join, page_command, start_command, stop_command,
};
pub(in crate::yard) use lifecycle::{automatic_starts_paused, recent_history};
pub(in crate::yard) use listener::{Exposure, exposure};
mod live;
mod logs;
mod routes;
mod stream;
pub(super) mod trees;
pub(super) mod usage;
mod watch;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use std::{io, thread};

use clap::Args;

use loft_ports::lock::Locked;
use serde_json::{Value, json};
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::{Home, HomeFile};

use super::args::{DEFAULT_PORT, host};
use super::commands::protocol;
use super::failure::Failure;
use super::page::{served, sessions};
use crate::finish::Finished;
use crate::json;
use crate::machine::version::VERSION;
use crate::out::format::Output;
use crate::out::outln;
use crate::yard::{clock, now};
use events::Sessions;
use listener::{Address, Listener, parse_address};

pub const SCHEMA: &str = "loft-yard-serve/2";

/// The longest a run waits for another page server to stop, or to finish starting.
const WAITING: Duration = Duration::from_secs(10);

/// How often a run looks again while it waits.
const AGAIN: Duration = Duration::from_millis(100);

/// The running page server, which every connection's thread shares.
pub struct Server {
    port: u16,
    token: String,
    instance: String,
    home: Home,
    /// How many changes the page server has seen to the files of the Yard Logs it serves.
    changes: AtomicU64,
    /// The latest changes, by their count, and the areas of the page each changed.
    recent: Mutex<VecDeque<(u64, Vec<live::Area>)>>,
    /// Set once it has looked at the files for the first time, before which it sees no change.
    looked: OnceLock<()>,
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
    Stopped,
    Running(Value),
    Serving(Listener, Arc<Server>, Value),
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Origin {
    Automatic,
    Command,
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
    /// given once for each specific address.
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
    /// Start independently and return after verifying the server.
    #[arg(long)]
    pub background: bool,
    /// Internal successor launched in its own process group.
    #[arg(long, hide = true, conflicts_with = "background")]
    independent: Option<Origin>,
    #[arg(long, hide = true, requires = "independent")]
    remaining_ms: Option<u64>,
    #[cfg(windows)]
    #[arg(long, hide = true, requires = "independent")]
    receipt: Option<uuid::Uuid>,
    #[command(flatten)]
    pub output: Output,
}

/// Records `events` as the page server records a post of them, by a process that holds the page
/// server's lock, so that none runs meanwhile: each appended to its session's event log, with
/// the session's files rebuilt from that log. Gives what the page server would answer: how many
/// it recorded and skipped, and which it rejected.
pub(in crate::yard) fn record_held(home: &Home, events: &[Value]) -> Value {
    let answer = events::Sessions::default().record_events(home, events);
    serde_json::from_slice(&answer.body).unwrap_or(Value::Null)
}

pub fn run(args: &ServeArgs) -> Finished {
    let as_json = args.output.json();
    let result = start(args);
    #[cfg(windows)]
    if let Some(id) = args.receipt {
        lifecycle::windows::report(id, &result);
    }
    match result {
        Ok(Started::Stopped) => {
            if as_json {
                json::print(&json::result(SCHEMA, "stopped", json!({}), Vec::new()));
            }
            Finished::success("stopped")
        }
        Ok(Started::Running(fields)) => {
            report("running", fields, as_json);
            Finished::success("running")
        }
        Ok(Started::Serving(listener, server, fields)) => {
            let restored = fields["restored"] == true;
            if restored {
                let message = format!(
                    "replacement failed. Service was restored on port {}. Run `loft yard doctor`.",
                    server.port
                );
                let _ = Failure::one("port", message).finish(SCHEMA, as_json);
            } else {
                report("serving", fields, as_json);
            }
            let following = Arc::clone(&server);
            thread::spawn(move || live::follow(&following, restored));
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
    start_by(args, lifecycle::Budget::new())
}

fn start_by(args: &ServeArgs, budget: lifecycle::Budget) -> Result<Started, Failure> {
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    if args.port == 0 {
        return Err(Failure::Usage("--port must be between 1 and 65535".into()));
    }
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
            Some(budget.0),
        )?;
    }
    if let Some(tree) = &args.tree {
        served::register(&home, tree, Some(budget.0))?;
    }
    if args.background {
        return lifecycle::launch(&home, args, &budget);
    }
    lifecycle::select(&home, args, budget)
}

fn serve(
    home: Home,
    lock: Locked,
    port: u16,
    addresses: &[Address],
    listener: Listener,
    restored: bool,
) -> Result<Started, Failure> {
    let instance = uuid::Uuid::new_v4().to_string();
    let token = token(&home)?;
    let recorded = json!({
        "instance": instance,
        "pid": std::process::id(),
        "version": VERSION,
        "formats": protocol::report()["formats"]["reads"].clone(),
        "listen": listener::recorded(addresses),
        "port":port,
    });
    home.remove(HomeFile::Stop)?;
    home.write(HomeFile::Server, format!("{recorded:#}\n").as_bytes())?;
    super::page::serving(port);
    let named = json!({
        "port": port,
        "pid": std::process::id(),
        "version": VERSION,
        "formats": recorded["formats"],
    });
    let server = Arc::new(Server {
        port,
        token,
        instance,
        home,
        changes: AtomicU64::new(0),
        recent: Mutex::new(VecDeque::new()),
        looked: OnceLock::new(),
        stopping: AtomicBool::new(false),
        busy: AtomicUsize::new(0),
        sessions: Sessions::default(),
        entries: trees::Entries::default(),
        _lock: lock,
    });
    let mut fields = named;
    fields["url"] = json!(address(port));
    if restored {
        fields["restored"] = json!(true);
    }
    Ok(Started::Serving(listener, server, fields))
}

/// The error a port that cannot be listened on gives.
fn held(port: u16, error: &io::Error) -> Failure {
    let message = if error.kind() == io::ErrorKind::AddrInUse {
        format!(
            "port {port} is held by another program, not a page server. Choose a free port with --port or run `loft yard doctor`."
        )
    } else {
        format!("port {port} cannot be listened on: {error}")
    };
    Failure::one("port", message)
}

/// The error of a page server that did not give up its lock when asked: one built before
/// `--replace` stops only for a newer version.
fn did_not_stop(running: Option<&discovery::Running>) -> Failure {
    let Some(running) = running else {
        return Failure::one(
            "stop",
            "another page server holds `~/.yard/server.lock` and did not give it up. Check the process manually and run `loft yard doctor`",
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

//! Independent, read-only observations. No check depends on a working host hook.
mod hooks;
mod hosts;
mod server;
mod workers;

use std::path::{Path, PathBuf};

use clap::Args;
use serde::Serialize;
use serde_json::json;
use yardlog::actor::identity::is_session_id;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::json;
use crate::machine::environment::directory;
use crate::machine::version::{VERSION, Version};
use crate::out::{format::Output, outln};
use crate::yard::{args::DEFAULT_PORT, failure::Failure};

const SCHEMA: &str = "loft-yard-doctor/1";

#[derive(Args)]
pub struct DoctorArgs {
    /// Next start port to check when no server holds the lock.
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,
    /// Existing Codex app server to ask for this directory's hook status.
    #[arg(long, value_name = "ABSOLUTE_PATH")]
    app_server_socket: Option<PathBuf>,
    /// The Claude Code session whose sight of the Loft mod's Yard tools, and whose events that are
    /// not recorded, to check.
    #[arg(long, value_name = "ID")]
    session: Option<String>,
    #[command(flatten)]
    output: Output,
}

#[derive(Serialize)]
struct Observation {
    check: &'static str,
    state: &'static str,
    detail: String,
    fault: bool,
}

#[derive(Default)]
struct Report(Vec<Observation>);

impl Report {
    fn note(&mut self, check: &'static str, state: &'static str, detail: impl Into<String>) {
        self.0.push(Observation {
            check,
            state,
            detail: detail.into(),
            fault: false,
        });
    }
    fn fault(&mut self, check: &'static str, state: &'static str, detail: impl Into<String>) {
        self.0.push(Observation {
            check,
            state,
            detail: detail.into(),
            fault: true,
        });
    }
    fn unknown(&mut self, check: &'static str) {
        self.note(
            check,
            "unknown",
            "This evidence is unavailable or unreadable.",
        );
    }
    fn finish(self, as_json: bool) -> Finished {
        let failed = self.0.iter().any(|row| row.fault);
        let outcome = if failed { "failed" } else { "checked" };
        if as_json {
            json::print(&json::result(
                SCHEMA,
                outcome,
                json!({"checks":self.0}),
                vec![],
            ));
        } else {
            for row in &self.0 {
                let prefix = ["  ", "! "][usize::from(row.fault)];
                outln!("{prefix}{} [{}] {}", row.check, row.state, row.detail);
            }
        }
        if failed {
            Finished::failure(outcome)
        } else {
            Finished::success(outcome)
        }
    }
}

fn safe_version(value: &str) -> Option<&str> {
    (value.len() <= 64 && Version::parse(value).is_some()).then_some(value)
}

pub fn run(root: &Path, args: &DoctorArgs) -> Finished {
    let as_json = args.output.json();
    if args.port == 0 {
        return Failure::Usage("--port must be between 1 and 65535".into()).finish(SCHEMA, as_json);
    }
    let session = args.session.as_deref();
    if session.is_some_and(|session| !is_session_id(session)) {
        return Failure::Usage("--session must name a session by its id".into())
            .finish(SCHEMA, as_json);
    }
    let codex = directory("CODEX_HOME", ".codex");
    let socket = match super::codex::app_server::endpoint(
        args.app_server_socket.as_deref(),
        codex.clone(),
        None,
    ) {
        Ok(path) => path,
        Err(message) => return Failure::Usage(message).finish(SCHEMA, as_json),
    };
    let mut report = Report::default();
    report.note("loft", "running", format!("Loft {VERSION}"));
    let cwd = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    let data_dirs = hosts::inspect(&mut report, (&cwd, session), codex.as_deref());
    hooks::inspect(&mut report, &cwd, socket.as_deref());
    if let Some(home) = Home::from_env() {
        report.note("home", "selected", home.dir().display().to_string());
        workers::inspect(&mut report, &home, data_dirs);
        server::inspect(&mut report, &home, args.port);
    } else {
        for name in [
            "home",
            "codex-workers",
            "codex-heartbeats",
            "claude-heartbeats",
            "server",
            "history",
        ] {
            report.unknown(name);
        }
    }
    report.finish(as_json)
}

//! `loft yard` (the `loft yard` commands Feature): Yard Client's one way in. Each command acts
//! on the Yard Log of the branch that the worktree holding its directory is on, or the agent's
//! working tree or `--tree` names in its place (`working_tree`), but `protocol`,
//! which needs no repository, `upgrade` and `backfill`, which act on every branch's under the
//! tree, `flush`, which reads the outbox and the kept sign-ins alone, `status`, which reads what
//! turns connected mode on besides, and `serve`, the page server, which serves every tree
//! registered with it. None sends a command event or asks for an update; in
//! connected mode, `write`, `task` and `published` only put the versions they wrote into the
//! outbox, `backfill` those Yard Log held before and those Yard Server refused, and `flush` alone
//! sends them to Yard Server.

pub mod args;
mod branch;
mod caller;
mod commands;
mod connected;
mod failure;
pub(crate) mod home_json;
mod hosts;
mod input;
pub mod merge;
mod page;
mod serve;
mod session;
mod working_tree;

use std::path::Path;
use std::sync::OnceLock;

use clap::Subcommand;
use loft_ports::clock::{Clock as _, SystemClock};
use yardlog::Time;

use crate::finish::Finished;
use crate::out::format::Output;
use commands::{
    answer, assembly, close, consultation, continuation, protocol, published, read, task, wait,
    withdraw, write,
};
use connected::{backfill, flush, status};
use failure::Failure;
use hosts::{claude, codex, upgrade};

/// The labels `loft publish` gives shipped Assemblies.
pub use commands::assembly::labels;

/// A `loft yard` command and its arguments.
#[derive(Subcommand)]
pub enum YardAction {
    /// Answer Claude Code's command hooks for the events a user's mod cannot hear.
    Claude {
        #[command(subcommand)]
        action: claude::Action,
    },
    /// Translate native Codex hooks and run their session worker.
    Codex {
        #[command(subcommand)]
        action: codex::Action,
    },
    /// Answer one native hook of the agent host `--provider` names.
    Hook(hosts::provider_hook::HookArgs),
    /// Check the local installation, hooks, workers and page server without changing them.
    Doctor(hosts::doctor::DoctorArgs),
    /// Read the branch's Yard Log: all of it, or what changed since a revision.
    Read(args::ReadArgs),
    /// Write a batch of blocks, read as JSON from `--input`, and send its questions, approvals
    /// and plans with `--send`.
    Write(args::WriteArgs),
    /// Withdraw an open submission.
    Withdraw(args::WithdrawArgs),
    /// Change fields of a task as Yard Log holds it, or with `--release` return the calling
    /// agent's active tasks to `open`.
    Task(args::TaskArgs),
    /// Record the tokens of a run no Loft hook saw, read as JSON from `--input`, toward the stage
    /// of the task it is recorded by.
    Usage(args::UsageArgs),
    /// Wait until a submission is answered or withdrawn, or Yard Log is closed, for at most
    /// `--timeout` seconds.
    Wait(args::WaitArgs),
    /// Close the branch's Yard Log once its work is finished.
    Close(args::CloseArgs),
    /// On the base branch, once `loft publish` is committed, record the publish in the Yard Log
    /// of the branch the merge brought in.
    Published(args::PublishedArgs),
    /// Record the person's answers and decisions given in the agent host's own dialog.
    Answer(args::AnswerArgs),
    /// Follow an Assembly along its line: start one on a branch of its own.
    Assembly {
        #[command(subcommand)]
        action: assembly::Action,
    },
    /// Record that a session continues one that ended, as after `/clear` or a resume.
    Continue(args::ContinueArgs),
    /// Report the protocol the `loft yard` commands speak, the yardlog formats they read and
    /// write, and whether the working tree of the directory, or of the session `--session` names,
    /// uses Loft.
    Protocol(args::ProtocolArgs),
    /// Bring every open Yard Log under the tree's `.yard/` up to this `loft`'s format.
    Upgrade(args::UpgradeArgs),
    /// In connected mode, send the outbox's versions to Yard Server, batch after batch, unless
    /// another flush is sending or Yard Server asked to come back later.
    Flush(args::FlushArgs),
    /// In connected mode, put into the outbox every version the Yard Logs under the tree's `.yard/`
    /// hold, as those written before it was turned on, and take back those that Yard Server
    /// refused; `loft yard flush` sends them.
    Backfill(args::BackfillArgs),
    /// Say whether the versions agents write leave the machine for Yard Server, and where they
    /// do not, why: what waits in the outbox, the last flush and the files moved into `dead/`.
    Status(args::StatusArgs),
    /// Report what the agents working on the branch consulted: the sums of its consultation
    /// files in all, by stage, by session and by agent type.
    Consultation(args::ConsultationArgs),
    /// Give the address of the branch's Yard Log on the Yard page, with a line on what the page
    /// shows, or say that no page server serves it.
    Page(args::PageArgs),
    /// Start or join the shared page server and resume automatic starts.
    Start(serve::StartArgs),
    /// Stop the shared page server and pause automatic starts.
    Stop(crate::out::format::Output),
    /// Run the page server on the loopback interface and the addresses `--listen` names, unless one
    /// of a newer `loft`, or of this version on those addresses or, with `--join`, on any, already
    /// serves the port; record the session as heard and its tree as served.
    Serve(serve::ServeArgs),
}

/// The caller a command names, by the host and the session it gives, and how the command reports an
/// error.
struct NamedCaller<'a> {
    host: &'a str,
    session: &'a str,
    schema: &'static str,
    output: &'a Output,
}

/// The host and the session, where a command names one, of the agent that runs it.
type By<'a> = (&'a str, Option<&'a String>);

/// The host and the session `writer` names.
fn by(writer: &args::Writer) -> By<'_> {
    (&writer.host, Some(&writer.session))
}

impl YardAction {
    /// The caller the command names; none where it names none, or takes none. The host and the
    /// session `loft yard usage` reads are of a run that no hook saw, and are no caller of it.
    fn caller(&self) -> Option<NamedCaller<'_>> {
        let ((host, session), schema, output) = match self {
            Self::Read(args) => {
                let agent = (&*args.agent.host, args.agent.session.as_ref());
                (agent, read::SCHEMA, &args.output)
            }
            Self::Protocol(args) => {
                let main = (&*args.host, args.session.as_ref());
                (main, protocol::SCHEMA, &args.output)
            }
            Self::Serve(args) => {
                let main = (&*args.host, args.session.as_ref());
                (main, serve::SCHEMA, &args.output)
            }
            Self::Continue(args) => {
                let main = (&*args.host, Some(&args.session));
                (main, continuation::SCHEMA, &args.output)
            }
            Self::Write(args) => (by(&args.writer), write::SCHEMA, &args.output),
            Self::Withdraw(args) => (by(&args.writer), withdraw::SCHEMA, &args.output),
            Self::Task(args) => (by(&args.writer), task::SCHEMA, &args.output),
            Self::Wait(args) => (by(&args.writer), wait::SCHEMA, &args.output),
            Self::Close(args) => (by(&args.writer), close::SCHEMA, &args.output),
            Self::Published(args) => (by(&args.writer), published::SCHEMA, &args.output),
            Self::Answer(args) => (by(&args.writer), answer::SCHEMA, &args.output),
            Self::Assembly { action } => action.caller()?,
            Self::Claude { .. }
            | Self::Codex { .. }
            | Self::Hook(_)
            | Self::Doctor(_)
            | Self::Usage(_)
            | Self::Upgrade(_)
            | Self::Flush(_)
            | Self::Backfill(_)
            | Self::Status(_)
            | Self::Consultation(_)
            | Self::Page(_)
            | Self::Start(_)
            | Self::Stop(_) => return None,
        };
        Some(NamedCaller {
            host,
            session: session?,
            schema,
            output,
        })
    }
}

/// Runs a `loft yard` command in `root`. A caller its host does not know is refused here, before
/// any command reads or changes a thing for it.
pub fn run(root: &Path, action: YardAction) -> Finished {
    if let Some(caller) = action.caller()
        && let Err(refused) = hosts::admit(caller.host, caller.session)
    {
        return refused.finish(caller.schema, caller.output.json());
    }
    match action {
        YardAction::Claude { action } => claude::run(action),
        YardAction::Codex { action } => codex::run(action),
        YardAction::Hook(args) => hosts::provider_hook::run(&args),
        YardAction::Read(args) => read::run(root, args),
        YardAction::Write(args) => write::run(root, args, hosts::pending),
        YardAction::Withdraw(args) => withdraw::run(root, args),
        YardAction::Task(args) => task::run(root, args),
        YardAction::Usage(args) => serve::usage::run(root, &args),
        YardAction::Wait(args) => wait::run(root, args, hosts::admit),
        YardAction::Close(args) => close::run(root, args),
        YardAction::Published(args) => published::run(root, args),
        YardAction::Answer(args) => answer::run(root, args),
        YardAction::Assembly { action } => assembly::run(root, action),
        YardAction::Continue(args) => continuation::run(&args, hosts::admit_continued),
        YardAction::Protocol(args) => protocol::run(root, &args),
        YardAction::Upgrade(args) => upgrade::run(root, &args),
        YardAction::Flush(args) => flush::run(&args),
        YardAction::Backfill(args) => backfill::run(root, &args),
        YardAction::Status(args) => status::run(root, &args),
        YardAction::Consultation(args) => consultation::run(root, &args),
        YardAction::Page(args) => serve::page_command::run(root, &args),
        YardAction::Doctor(args) => hosts::doctor::run(root, &args),
        YardAction::Start(args) => serve::start_command(&args),
        YardAction::Stop(output) => serve::stop_command(&output),
        YardAction::Serve(args) => serve::run(&args),
    }
}

/// The run's one clock, as the environment sets it. Every reading of the time and every wait of
/// a `loft yard` command goes through it, so that where time passes only as the run waits, each
/// reading follows the waits made before it.
fn clock() -> &'static SystemClock {
    static CLOCK: OnceLock<SystemClock> = OnceLock::new();
    CLOCK.get_or_init(SystemClock::from_env)
}

/// The time now, as the clock gives it: `SOURCE_DATE_EPOCH` where it is set.
fn now() -> Result<Time, Failure> {
    let seconds = clock()
        .now()
        .map_err(|error| Failure::one("clock", error.to_string()))?;
    Time::from_unix_seconds(seconds).map_err(|error| Failure::one("clock", error.to_string()))
}

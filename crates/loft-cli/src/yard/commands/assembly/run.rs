//! `loft yard assembly run` (the Feature "Record an Assembly's checks"): the adapter records a
//! run of a check declared in the agent's working stage from the shell command it sees, measured
//! rather than reported. Before the command runs, `--command` records the run's start where the
//! command runs such a check, and nothing where it runs none; after it, `--end` with `--exit`
//! records the run's end with the exit code. The shell command's line is never kept, nor echoed:
//! a run records the check as declared. The adapters call [`started`] and [`ended`] in process,
//! and post the programs of an Assembly's shell command that runs no declared check.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::Agent;
use yardlog::assembly::checks::declared;
use yardlog::record::keys::RunKey;
use yardlog::write::runs::{Started, Unrun, end, start};

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, DEFAULT_PORT, Writer};
use crate::yard::branch::{self, Branch, Unapplied, log_of};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-run/1";

#[derive(Args)]
pub struct RunArgs {
    /// The shell command the agent is about to run: its run's start is recorded where it runs a
    /// check declared in the agent's working stage. The command's line is never kept.
    #[arg(
        long,
        value_name = "TEXT",
        required_unless_present = "end",
        conflicts_with = "end"
    )]
    pub command: Option<String>,
    /// The key of the run whose shell command ended, to record its end.
    #[arg(long, value_name = "RUN", requires = "exit")]
    pub end: Option<String>,
    /// The exit code the run's shell command ended with.
    #[arg(
        long,
        value_name = "CODE",
        requires = "end",
        allow_negative_numbers = true
    )]
    pub exit: Option<i64>,
    #[command(flatten)]
    pub writer: Writer,
    #[command(flatten)]
    pub beyond: Beyond,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: RunArgs) -> Finished {
    let as_json = args.output.json();
    let done = attempt(root, args);
    failure::end(SCHEMA, as_json, done, |outcome, fields| {
        let run = &fields["run"];
        let check = run["check"].as_str().unwrap_or_default();
        match outcome {
            "started" => format!(
                "Recorded the start of run {} of `{check}` in {}",
                run["key"].as_str().unwrap_or_default(),
                run["stage"].as_str().unwrap_or_default()
            ),
            "ended" => format!(
                "Recorded the end of run {} with the exit code {}",
                run["key"].as_str().unwrap_or_default(),
                run["exit"]
            ),
            _ => "The command runs no check declared in the agent's working stage; nothing was \
                  recorded"
                .to_owned(),
        }
    })
}

fn attempt(dir: &Path, args: RunArgs) -> Result<(&'static str, Value), Failure> {
    let caller = Caller::new(&args.writer.clone().into());
    let dir = &target(
        dir,
        args.writer.tree.as_deref(),
        caller.agent.as_ref(),
        Follows::Work,
    )?;
    let branch = Branch::locate(dir, args.beyond)?;
    let agent = caller.agent().clone();
    let at = crate::yard::now()?;
    let done = match (args.command, args.end, args.exit) {
        (Some(command), _, _) => match record_start(&branch, &agent, &command)? {
            Shell::Run(started) => {
                let mut fields = branch.fields(started.revision);
                fields["run"] = json!({
                    "key": started.key.to_string(),
                    "check": started.check,
                    "stage": started.stage.as_str(),
                });
                ("started", fields)
            }
            Shell::Unchecked | Shell::Outside => ("unmatched", branch.located()),
        },
        (None, Some(run), Some(exit)) => {
            let key = run_key(&run)
                .ok_or_else(|| Failure::Usage(format!("`{run}` is not the key of a run")))?;
            let revision = record_end(&branch, &agent, key, exit)?;
            let mut fields = branch.fields(revision);
            fields["run"] = json!({"key": key.to_string(), "exit": exit});
            ("ended", fields)
        }
        _ => unreachable!("clap requires `--command`, or `--end` with `--exit`"),
    };
    if done.0 != "unmatched" {
        wrote(&agent, branch.tree(), at);
    }
    Ok(done)
}

/// The key of a run, as text gives it.
pub fn run_key(text: &str) -> Option<RunKey> {
    yardlog::Key::parse(text.trim()).ok().map(RunKey::new)
}

/// What the start of a shell command records in its agent's Yard Log.
pub enum Shell {
    /// The start of the run of a check the agent's working stage declares, with Yard Log's
    /// revision.
    Run(Started),
    /// Nothing, in an Assembly: the command runs no declared check, and is counted by its
    /// programs.
    Unchecked,
    /// Nothing: there is no Yard Log, or it is not an Assembly's.
    Outside,
}

/// Records the start of the run of the check `command` runs, by `agent`, where it runs one its
/// working stage declares. Yard Log is only read where the command runs no such check, so that a
/// command that runs none waits on no lock.
fn record_start(branch: &Branch, agent: &Agent, command: &str) -> Result<Shell, Failure> {
    // The root alone says whether Yard Log is an Assembly's; only an Assembly's reads further.
    if !matches!(branch.store.read_root()?, Some(Ok(root)) if root.assembly.is_some()) {
        return Ok(Shell::Outside);
    }
    let held = branch.store.read()?;
    let Some(log) = log_of(&held).filter(|log| log.assembly().is_some()) else {
        return Ok(Shell::Outside);
    };
    if declared(log, agent, command).is_none() {
        return Ok(Shell::Unchecked);
    }
    let at = crate::yard::now()?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(()))?;
        let started = start(&mut log, agent, command, at).ok_or(Unapplied::Refused(()))?;
        Ok((log, started))
    })?;
    // A stage that stopped declaring the check between the read and the update runs none.
    Ok(applied.map_or(Shell::Unchecked, Shell::Run))
}

/// Records the end of the run `key` by `agent` with the exit code `exit`; gives Yard Log's
/// revision.
fn record_end(branch: &Branch, agent: &Agent, key: RunKey, exit: i64) -> Result<u64, Failure> {
    let at = crate::yard::now()?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let revision = end(&mut log, key, (agent, at), exit)
            .map_err(|unrun| Unapplied::Refused(refusal(&unrun)))?;
        Ok((log, revision))
    })?;
    match applied {
        Ok(revision) => Ok(revision),
        Err(error) => Err(branch.refused(&branch.store.read()?, vec![error])),
    }
}

fn refusal(unrun: &Unrun) -> Value {
    let kind = match unrun {
        Unrun::Closed => "closed",
        Unrun::Unknown(_) => "unknown-run",
        Unrun::Ended(_) => "ended",
    };
    failure::error(kind, &unrun.to_string())
}

/// The branch whose Yard Log `agent`'s work in `dir` goes to, as an adapter's hook finds it.
fn branch_of(dir: &Path, agent: &Agent) -> Option<Branch> {
    let dir = target(dir, None, Some(agent), Follows::Work).ok()?;
    Branch::locate(&dir, Beyond { port: DEFAULT_PORT }).ok()
}

/// Records, for an adapter's hook, the start of the run of the declared check the shell command
/// `command` of `agent` in `dir` runs, where it runs one; says what it recorded. A run that
/// could not be recorded is outside Yard Log.
pub fn started(dir: &Path, agent: &Agent, command: &str) -> Shell {
    let Some(branch) = branch_of(dir, agent) else {
        return Shell::Outside;
    };
    let shell = record_start(&branch, agent, command).unwrap_or(Shell::Outside);
    if let Shell::Run(..) = shell {
        let _ = crate::yard::now().map(|at| wrote(agent, branch.tree(), at));
    }
    shell
}

/// Records, for an adapter's hook, the end of the run `key` of `agent` in `dir` with the exit
/// code `exit`; says whether it was recorded.
pub fn ended(dir: &Path, agent: &Agent, key: RunKey, exit: i64) -> bool {
    let Some(branch) = branch_of(dir, agent) else {
        return false;
    };
    record_end(&branch, agent, key, exit).is_ok()
}

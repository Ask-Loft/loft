//! `loft yard assembly run` (the Feature "Record an Assembly's checks"): the adapter records the
//! runs of the checks declared in the agent's working stage from the shell command it sees,
//! measured rather than reported. Before the command runs, `--command` records the start of a run
//! of each such check the command runs, and nothing where it runs none; after it, `--end` with
//! `--exit` records the runs' end with the command's exit code. The shell command's line is never
//! kept, nor echoed: a run records the check as declared. The adapters call [`started`] and
//! [`ended`] in process, and post the programs of an Assembly's shell command that runs no
//! declared check.

use std::path::Path;

use clap::Args;
use serde_json::{Value, json};
use yardlog::assembly::checks::declared;
use yardlog::record::keys::RunKey;
use yardlog::write::runs::{Settled, Started, Unrun, end, settle, start};
use yardlog::{Actor, Agent, Time, YardLog};
use yardlog_store::Held;

use crate::finish::Finished;
use crate::out::format::Output;
use crate::yard::args::{Beyond, DEFAULT_PORT, OnBranch, Writer};
use crate::yard::branch::{self, Branch, Unapplied, log_of};
use crate::yard::caller::Caller;
use crate::yard::failure::{self, Failure};
use crate::yard::session::consult::runs_check;
use crate::yard::working_tree::{Follows, target, wrote};

pub const SCHEMA: &str = "loft-yard-assembly-run/1";

#[derive(Args)]
pub struct RunArgs {
    /// The shell command the agent is about to run: the start of a run is recorded of each check
    /// declared in the agent's working stage that it runs. The command's line is never kept.
    #[arg(
        long,
        value_name = "TEXT",
        required_unless_present = "end",
        conflicts_with = "end"
    )]
    pub command: Option<String>,
    /// The key of a run whose shell command ended, to record its end; given again for each run
    /// the command made.
    #[arg(long, value_name = "RUN", requires = "exit")]
    pub end: Vec<String>,
    /// The exit code the runs' shell command ended with.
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
    pub beyond: OnBranch,
    #[command(flatten)]
    pub output: Output,
}

pub fn run(root: &Path, args: RunArgs) -> Finished {
    let as_json = args.output.json();
    let done = attempt(root, args);
    failure::end(SCHEMA, as_json, done, |outcome, fields| {
        let runs = fields["runs"].as_array().into_iter().flatten();
        let text = |run: &Value, field: &str| run[field].as_str().unwrap_or_default().to_owned();
        let lines: Vec<String> = match outcome {
            "started" => runs
                .map(|run| {
                    let (key, check) = (text(run, "key"), text(run, "check"));
                    let stage = text(run, "stage");
                    format!("Recorded the start of run {key} of `{check}` in {stage}")
                })
                .collect(),
            "ended" => runs
                .map(|run| {
                    let (key, exit) = (text(run, "key"), &run["exit"]);
                    format!("Recorded the end of run {key} with the exit code {exit}")
                })
                .collect(),
            _ => vec![
                "The command runs no check declared in the agent's working stage, or does not end \
                 with its exit code; nothing was recorded"
                    .to_owned(),
            ],
        };
        lines.join("\n")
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
    let done = match (args.command, args.exit) {
        (Some(command), _) => match record_start(&branch, &agent, &command, |_| true)? {
            Shell::Runs(started) => {
                let mut fields = branch.fields(started.revision);
                let stage = started.stage.as_str();
                fields["runs"] = (started.runs.iter())
                    .map(|(key, check)| {
                        json!({"key": key.to_string(), "check": check, "stage": stage})
                    })
                    .collect();
                ("started", fields)
            }
            Shell::Unchecked | Shell::Outside => ("unmatched", branch.located()),
        },
        (None, Some(exit)) => {
            let keys = (args.end.iter())
                .map(|run| {
                    run_key(run)
                        .ok_or_else(|| Failure::Usage(format!("`{run}` is not the key of a run")))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let revision = record_end(&branch, &agent, &keys, exit)?;
            let mut fields = branch.fields(revision);
            fields["runs"] = (keys.iter())
                .map(|key| json!({"key": key.to_string(), "exit": exit}))
                .collect();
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
    /// The start of a run of each check of the agent's working stage that the command runs.
    Runs(Started),
    /// Nothing, in an Assembly: the command runs no declared check, and is counted by its
    /// programs.
    Unchecked,
    /// Nothing: there is no Yard Log, it is not an Assembly's, or the runs are not to start.
    Outside,
}

/// Yard Log of `branch`, opened for `agent`'s change as every command opens it for one: with the
/// merge its base branch shows recorded first, so that no run moves the time of the merge.
fn opened(branch: &Branch, agent: &Agent) -> Result<Held, Failure> {
    branch.open(crate::yard::now()?, || Ok(Actor::Agent(agent.clone())))
}

/// Records the start of a run, by `agent`, of each check of its working stage that `command`
/// runs, once `kept` is given the runs, each with its check, and says that they are to start. Yard Log
/// is only read where the command runs no such check, so that a command that runs none waits on no
/// lock. A shipped Assembly takes no run.
fn record_start(
    branch: &Branch,
    agent: &Agent,
    command: &str,
    kept: impl FnOnce(&[(RunKey, String)]) -> bool,
) -> Result<Shell, Failure> {
    // The root alone says whether Yard Log is an Assembly's; only an Assembly's reads further.
    if !matches!(branch.store.read_root()?, Some(Ok(root)) if root.assembly.is_some()) {
        return Ok(Shell::Outside);
    }
    let held = branch.store.read()?;
    let Some(log) = log_of(&held).filter(|log| log.assembly().is_some()) else {
        return Ok(Shell::Outside);
    };
    let runs = |check: &str| runs_check(command, check);
    if declared(log, agent, runs).is_none() {
        return Ok(Shell::Unchecked);
    }
    if branch.merged(&opened(branch, agent)?)? {
        return Ok(Shell::Unchecked);
    }
    let at = crate::yard::now()?;
    let applied = branch.update(|current| {
        // A stage that stopped declaring the check between the read and the update runs none.
        let mut log = current.ok_or(Unapplied::Refused(Shell::Unchecked))?;
        let started = start(&mut log, agent, runs, at);
        let started = started.ok_or(Unapplied::Refused(Shell::Unchecked))?;
        // Nothing of Yard Log is saved yet.
        if !kept(&started.runs) {
            return Err(Unapplied::Refused(Shell::Outside));
        }
        Ok((log, started))
    })?;
    Ok(applied.map_or_else(|instead| instead, Shell::Runs))
}

/// Records the end of the runs `keys` by `agent` with the exit code `exit`; gives Yard Log's
/// revision.
fn record_end(branch: &Branch, agent: &Agent, keys: &[RunKey], exit: i64) -> Result<u64, Failure> {
    branch.refuse_if_merged(&opened(branch, agent)?)?;
    let at = crate::yard::now()?;
    let applied = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(branch::absent()))?;
        let revision = end(&mut log, keys, (agent, at), exit)
            .map_err(|unrun| Unapplied::Refused(refusal(&log, &unrun)))?;
        Ok((log, revision))
    })?;
    match applied {
        Ok(revision) => Ok(revision),
        Err(error) => Err(branch.refused(&branch.store.read()?, vec![error])),
    }
}

/// The error of the end of a run refused to Yard Log `log` as `unrun` says.
fn refusal(log: &YardLog, unrun: &Unrun) -> Value {
    let message = unrun.to_string();
    match unrun {
        Unrun::Closed => branch::closed(Some(log), &message),
        Unrun::Unknown(_) => failure::error("unknown-run", &message),
        Unrun::Ended(_) => failure::error("ended", &message),
    }
}

/// The branch whose Yard Log `agent`'s work in `dir` goes to, as an adapter's hook finds it.
pub fn branch_of(dir: &Path, agent: &Agent) -> Option<Branch> {
    let dir = target(dir, None, Some(agent), Follows::Work).ok()?;
    Branch::locate(&dir, Beyond { port: DEFAULT_PORT }).ok()
}

/// Records, for an adapter's hook, the start of a run of each declared check the shell command
/// `command` of `agent` runs, in the Yard Log of `branch`; says what it recorded. Before Yard Log is
/// saved, `kept` is given the runs and says whether they are to start. A run that could not be
/// recorded is outside Yard Log.
pub fn started(
    branch: &Branch,
    agent: &Agent,
    command: &str,
    kept: impl FnOnce(&[(RunKey, String)]) -> bool,
) -> Shell {
    let shell = record_start(branch, agent, command, kept).unwrap_or(Shell::Outside);
    if let Shell::Runs(..) = shell {
        let _ = crate::yard::now().map(|at| wrote(agent, branch.tree(), at));
    }
    shell
}

/// Records, for a hook of `agent`'s adapter, that the runs `keys`, which one shell command made,
/// ended at `at` with its exit code `exit`, in the Yard Log of `branch`, as the act of the agent that
/// started them. Gives whether nothing of it is left to record, as where the Assembly is shipped: a
/// Yard Log that does not hold them now, or that this fails to read, may take it yet.
pub fn ended(
    branch: &Branch,
    agent: &Agent,
    keys: &[RunKey],
    (at, exit): (Time, i64),
) -> Result<bool, Failure> {
    if branch.merged(&opened(branch, agent)?)? {
        return Ok(true);
    }
    let taken = branch.update(|current| {
        let mut log = current.ok_or(Unapplied::Refused(Settled::NotHeld))?;
        match settle(&mut log, keys, at, exit) {
            Settled::Ended => Ok((log, ())),
            left => Err(Unapplied::Refused(left)),
        }
    })?;
    Ok(matches!(taken, Ok(()) | Err(Settled::Over)))
}

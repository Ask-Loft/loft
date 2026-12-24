//! Recording the runs of an Assembly's declared checks (the Feature "Record an Assembly's
//! checks"): the adapter records a run's start, by the agent that runs it, before the shell
//! command runs, and its end with the exit code after it, each as an Act of Yard Log; the agent
//! writes what the run found as its summary, which leaves the run's command, times and exit code
//! as they were measured. A run keeps none of the command's output.

use crate::actor::act::{Actor, Agent, Time};
use crate::assembly::checks::declared;
use crate::input::{Fault, SummaryInput};
use crate::log::{Run, RunEnd, YardLog};
use crate::record::keys::{Handle, RunKey};

/// The starts of the runs one shell command makes, as recorded by one Act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// Each run with the check it runs, as declared.
    pub runs: Vec<(RunKey, String)>,
    /// The id of the stage that holds them.
    pub stage: Handle,
    pub revision: u64,
}

/// Why a run's end was not recorded; nothing is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unrun {
    #[error("Yard Log is closed")]
    Closed,
    #[error("Yard Log holds no run {0}")]
    Unknown(RunKey),
    #[error("run {0} has ended already")]
    Ended(RunKey),
}

/// Records, by `agent` at `at`, the start of a run of each declared check that a shell command
/// runs, as `runs` says of each check, in the agent's working stage. Records nothing, and gives
/// none, where the command runs no check its working stage declares, Yard Log is plain, or it is
/// closed.
#[must_use]
pub fn start(
    log: &mut YardLog,
    agent: &Agent,
    runs: impl Fn(&str) -> bool,
    at: Time,
) -> Option<Started> {
    if log.is_closed() {
        return None;
    }
    let (stage, checks) = declared(log, agent, runs)?;
    let runs: Vec<(RunKey, String)> = (checks.into_iter())
        .map(|check| (RunKey::mint(), check.to_owned()))
        .collect();
    let act = super::act(log, at, Actor::Agent(agent.clone()));
    let file = (log.stages.iter_mut())
        .find(|file| file.stage.key.stage() == stage)
        .expect("the working stage is one of Yard Log's");
    file.runs.extend(runs.iter().map(|(key, check)| Run {
        key: *key,
        check: check.clone(),
        act: act.clone(),
        end: None,
        summary: None,
    }));
    Some(Started {
        runs,
        stage: file.stage.id.clone(),
        revision: act.revision,
    })
}

/// Records, by `agent` at `at`, the end of each of the runs `keys`, which one shell command
/// made, with its exit code `exit`; gives Yard Log's revision.
///
/// # Errors
///
/// Yard Log is closed, holds no run of a key, or that run has ended already; none ends then.
pub fn end(
    log: &mut YardLog,
    keys: &[RunKey],
    (agent, at): (&Agent, Time),
    exit: i64,
) -> Result<u64, Unrun> {
    if log.is_closed() {
        return Err(Unrun::Closed);
    }
    for &key in keys {
        let run = run_mut(log, key).ok_or(Unrun::Unknown(key))?;
        if run.end.is_some() {
            return Err(Unrun::Ended(key));
        }
    }
    let act = super::act(log, at, Actor::Agent(agent.clone()));
    for &key in keys {
        run_mut(log, key).expect("found above").end = Some(RunEnd { at: act.at, exit });
    }
    Ok(act.revision)
}

/// What the end of the runs one shell command made came to, as [`settle`] took it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// It is recorded of each that had no end.
    Ended,
    /// None takes an end any more: each has one, or Yard Log is closed.
    Over,
    /// Yard Log holds none of them.
    NotHeld,
}

/// Records at `at` the end of those of the runs `keys`, which one shell command made, that Yard Log
/// holds with none, with its exit code `exit`: the act of the agent that started them, whoever
/// tells of it. Nothing changes unless it gives [`Settled::Ended`].
pub fn settle(log: &mut YardLog, keys: &[RunKey], at: Time, exit: i64) -> Settled {
    let runs = log.stages.iter().flat_map(|file| &file.runs);
    let held: Vec<&Run> = runs.filter(|run| keys.contains(&run.key)).collect();
    if held.is_empty() {
        return Settled::NotHeld;
    }
    let open: Vec<&&Run> = held.iter().filter(|run| run.end.is_none()).collect();
    let Some(Actor::Agent(agent)) = open.first().map(|run| run.act.actor.clone()) else {
        return Settled::Over;
    };
    let open: Vec<RunKey> = open.iter().map(|run| run.key).collect();
    end(log, &open, (&agent, at), exit).map_or(Settled::Over, |_| Settled::Ended)
}

/// Keeps each of `summaries` with the run it names, in place of any summary it held; the run's
/// command, times and exit code stay as they were.
///
/// # Errors
///
/// A fault for each summary that names a run Yard Log does not hold; none is kept then.
pub fn summarize(log: &mut YardLog, summaries: &[SummaryInput]) -> Result<(), Vec<Fault>> {
    let faults: Vec<Fault> = summaries
        .iter()
        .filter(|summary| run_mut(log, summary.run).is_none())
        .map(|summary| Fault {
            block: summary.place.clone(),
            field: "run".to_owned(),
            message: format!("names no run {} of Yard Log", summary.run),
        })
        .collect();
    if !faults.is_empty() {
        return Err(faults);
    }
    for summary in summaries {
        run_mut(log, summary.run).expect("checked above").summary = Some(summary.markdown.clone());
    }
    Ok(())
}

fn run_mut(log: &mut YardLog, key: RunKey) -> Option<&mut Run> {
    (log.stages.iter_mut())
        .flat_map(|file| &mut file.runs)
        .find(|run| run.key == key)
}

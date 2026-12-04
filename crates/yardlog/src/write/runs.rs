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

/// A run's start, as recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub key: RunKey,
    /// The check it runs, as declared.
    pub check: String,
    /// The id of the stage that holds it.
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

/// Records, by `agent` at `at`, the start of the run of the declared check that the shell
/// command `command` runs, in the agent's working stage. Records nothing, and gives none, where
/// the command runs no check its working stage declares, Yard Log is plain, or it is closed.
#[must_use]
pub fn start(log: &mut YardLog, agent: &Agent, command: &str, at: Time) -> Option<Started> {
    if log.is_closed() {
        return None;
    }
    let (stage, check) = declared(log, agent, command)?;
    let check = check.to_owned();
    let act = super::act(log, at, Actor::Agent(agent.clone()));
    let key = RunKey::mint();
    let file = (log.stages.iter_mut())
        .find(|file| file.stage.key.stage() == stage)
        .expect("the working stage is one of Yard Log's");
    file.runs.push(Run {
        key,
        check: check.clone(),
        act: act.clone(),
        end: None,
        summary: None,
    });
    Some(Started {
        key,
        check,
        stage: file.stage.id.clone(),
        revision: act.revision,
    })
}

/// Records, by `agent` at `at`, the end of the run `key` with the exit code `exit`; gives Yard
/// Log's revision.
///
/// # Errors
///
/// Yard Log is closed, holds no run `key`, or the run has ended already.
pub fn end(
    log: &mut YardLog,
    key: RunKey,
    (agent, at): (&Agent, Time),
    exit: i64,
) -> Result<u64, Unrun> {
    if log.is_closed() {
        return Err(Unrun::Closed);
    }
    let run = run_mut(log, key).ok_or(Unrun::Unknown(key))?;
    if run.end.is_some() {
        return Err(Unrun::Ended(key));
    }
    let act = super::act(log, at, Actor::Agent(agent.clone()));
    run_mut(log, key).expect("found above").end = Some(RunEnd { at: act.at, exit });
    Ok(act.revision)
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

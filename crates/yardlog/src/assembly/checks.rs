//! The checks of an Assembly's stages and their runs, apart from any I/O (the Feature "Record an
//! Assembly's checks"): which declared check a shell command runs, in which stage, and how a run
//! stands. A run is measured, not reported: it passed or failed by its exit code, and one that
//! has no end once its agent's session stopped, or once the Assembly was paused, was interrupted.

use crate::actor::act::{Agent, Time};
use crate::log::{Run, YardLog};
use crate::query;
use crate::record::body::Body;
use crate::record::keys::{BlockKey, StageKey};

/// How a run of a check stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    /// Started, with no end yet, its agent's session still heard and the Assembly not paused.
    Running,
    /// Ended with the exit code 0.
    Passed,
    /// Ended with any other exit code.
    Failed,
    /// Started and never ended, its agent's session stopped or the Assembly paused since.
    Interrupted,
}

impl RunState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }
}

/// Whether the shell command `command` runs the check `check`: the check's command line appears
/// in it whole, bounded on each side by the command's start or end, white space or a shell
/// operator. A check of nothing but white space is run by no command.
#[must_use]
pub fn runs(command: &str, check: &str) -> bool {
    let check = check.trim();
    if check.is_empty() {
        return false;
    }
    let bound = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || ";&|()".contains(c));
    command.match_indices(check).any(|(at, _)| {
        bound(command[..at].chars().next_back())
            && bound(command[at + check.len()..].chars().next())
    })
}

/// The stage of the Assembly whose Yard Log is `log` that is `agent`'s working stage and declares
/// a check that `command` runs, by its key, with the check as declared: the agent's active stage,
/// or, for a subagent with none, its main agent's. None for a plain Yard Log, and where the
/// command runs no check its working stage declares.
#[must_use]
pub fn declared<'a>(log: &'a YardLog, agent: &Agent, command: &str) -> Option<(StageKey, &'a str)> {
    log.assembly()?;
    let main = Agent {
        subagent: None,
        ..agent.clone()
    };
    let active = |agent: &Agent| -> Vec<BlockKey> {
        (query::active_stages_of(log, agent))
            .map(|stage| stage.key)
            .collect()
    };
    let own = active(agent);
    let working = if own.is_empty() && agent.subagent.is_some() {
        active(&main)
    } else {
        own
    };
    let stages = log.stages.iter().map(|file| &file.stage);
    stages
        .filter(|stage| working.contains(&stage.key))
        .find_map(|stage| {
            let Body::Stage(body) = &stage.current().body else {
                return None;
            };
            let check = body.checks.iter().find(|check| runs(command, check))?;
            Some((stage.key.stage(), check.as_str()))
        })
}

/// How `run` of the Yard Log `log` stands, its agent's session `stopped` or not, and the
/// Assembly read as paused by an interruption since `interrupted` where it is: ended, by its exit
/// code; otherwise interrupted where the session stopped or a pause started after the run did.
#[must_use]
pub fn state(log: &YardLog, run: &Run, stopped: bool, interrupted: Option<Time>) -> RunState {
    if let Some(end) = &run.end {
        return if end.exit == 0 {
            RunState::Passed
        } else {
            RunState::Failed
        };
    }
    let paused = (log.assembly().into_iter())
        .flat_map(|assembly| &assembly.pauses)
        .map(|pause| pause.since.unwrap_or(pause.deed.act.at))
        .chain(interrupted)
        .any(|since| since >= run.act.at);
    if stopped || paused {
        RunState::Interrupted
    } else {
        RunState::Running
    }
}

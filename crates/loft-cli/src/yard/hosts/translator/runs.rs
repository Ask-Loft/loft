//! The runs of an Assembly's declared checks (the Feature "Record an Assembly's checks"), for
//! every provider alike: before a shell call that nothing refuses, the start of a run is recorded
//! of each check declared in the agent's working stage that its command runs, and the session's
//! activity keeps the runs' keys by the call; after the call, their end with the exit code the
//! host supplies. A call that ends with none, or whose end no hook hears, leaves the runs with no
//! end: they read as interrupted once the session stops or the Assembly is paused, and never as
//! passed. A shell call of an Assembly that runs no declared check comes to a `shell` event that
//! names only the programs it runs. A call without an id is passed over, since no end could be
//! told to be its own.
//!
//! Yard Log takes a run's start and end under its own lock, so both are recorded before the
//! session's lock is taken.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use yardlog::Agent;

use super::observation::{Ended, Observation, Tool, Work};
use crate::yard::commands::assembly::run::{Shell, branch_of, ended, run_key, started};
use crate::yard::now;
use crate::yard::session::event::shell_event;

/// The most calls whose runs a session keeps at once, as it keeps the commits of its shell calls.
const KEPT: usize = 64;

/// What the start of a shell call recorded.
pub enum Begun {
    /// The start of the runs it makes.
    Runs(Started),
    /// Nothing, in an Assembly none of whose declared checks it runs: the `shell` event of it.
    Unchecked(Value),
}

/// The runs a call started, in the worktree whose Yard Log holds them, which stays theirs wherever the
/// agent works by the call's end.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Started {
    tree: String,
    runs: Vec<String>,
}

/// The runs of declared checks that are under way, by the call that started them, oldest first.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Runs(Vec<(String, Started)>);

impl Runs {
    fn of(&self, call: &str) -> Option<&Started> {
        let mut runs = self.0.iter();
        runs.find(|(kept, _)| kept == call)
            .map(|(_, started)| started)
    }

    /// Keeps the runs `started` by `call`.
    pub fn keep(&mut self, call: &str, started: Started) {
        self.0.push((call.to_owned(), started));
        let over = self.0.len().saturating_sub(KEPT);
        self.0.drain(..over);
    }

    /// Forgets the runs of `call`, which is over.
    pub fn forget(&mut self, call: &str) {
        self.0.retain(|(kept, _)| kept != call);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Records the start of the runs that the shell call `tool` of `agent`, which nothing refuses, makes
/// as it sets out to do `work`. A call told of again while its runs are under way starts none.
pub fn start(
    observation: &Observation,
    agent: &Agent,
    (tool, work): (Tool, &Work),
    under_way: &Runs,
) -> Option<Begun> {
    let (command, call) = (work.command_line()?, tool.call()?);
    if under_way.of(call).is_some() {
        return None;
    }
    let dir = observation.scene.dir();
    let branch = branch_of(Path::new(dir), agent)?;
    match started(&branch, agent, command) {
        Shell::Runs(started) => {
            let runs = started.runs.iter().map(|(run, _)| run.to_string());
            Some(Begun::Runs(Started {
                tree: branch.tree().display().to_string(),
                runs: runs.collect(),
            }))
        }
        Shell::Unchecked => {
            let at = observation.at.or_else(|| now().ok())?;
            let event = shell_event(agent, dir, work.commands(), at);
            Some(Begun::Unchecked(event))
        }
        Shell::Outside => None,
    }
}

/// Records the end of the runs `under_way` that the call `tool` of `agent` made, where the host supplied
/// the exit code the call `finished` with. Nothing is read for a call that made none.
pub fn end(agent: &Agent, (tool, finished): (Tool, &Ended), under_way: &Runs) {
    let started = tool.call().and_then(|call| under_way.of(call));
    if let (Some(started), Some(exit)) = (started, finished.exit) {
        let runs = started.runs.iter().filter_map(|run| run_key(run));
        ended(
            Path::new(&started.tree),
            agent,
            &runs.collect::<Vec<_>>(),
            exit,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{KEPT, Runs, Started};

    fn started(run: &str) -> Started {
        Started {
            tree: "/tree".to_owned(),
            runs: vec![run.to_owned()],
        }
    }

    fn of<'a>(runs: &'a Runs, call: &str) -> Option<&'a str> {
        runs.of(call).map(|started| &*started.runs[0])
    }

    #[test]
    fn a_call_s_runs_are_found_by_its_very_id_until_it_is_over() {
        let mut runs = Runs::default();
        runs.keep("one", started("first"));
        runs.keep("other", started("second"));
        assert_eq!(of(&runs, "one"), Some("first"));
        assert_eq!(of(&runs, "on"), None);
        runs.forget("one");
        assert_eq!(of(&runs, "one"), None);
        assert_eq!(of(&runs, "other"), Some("second"));
    }

    #[test]
    fn runs_whose_end_is_never_told_are_forgotten_oldest_first() {
        let mut runs = Runs::default();
        for at in 0..=KEPT {
            runs.keep(&at.to_string(), started(&at.to_string()));
        }
        assert_eq!(of(&runs, "0"), None);
        assert_eq!(of(&runs, "1"), Some("1"));
        assert_eq!(of(&runs, &KEPT.to_string()), Some(&*KEPT.to_string()));
    }
}

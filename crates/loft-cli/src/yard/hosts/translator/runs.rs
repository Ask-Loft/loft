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
//! session's lock is taken. An adapter whose hooks may tell of one call twice, or lose what they
//! came to, keeps a run before Yard Log saves its start ([`Keep`]), so that a run is started once,
//! and never one whose end could not be told: its session's lock is taken under Yard Log's then, and
//! Yard Log's never under its. The end goes to the Yard Log that holds the start, whichever branch its
//! worktree is on by then, as the act of the agent that started the run, whomever the host names. An
//! end that Yard Log cannot take yet, as while a checkout has put its folder away, waits in the
//! session's activity for the next hook, until the session ends.

use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use yardlog::record::keys::RunKey;
use yardlog::{Agent, Time};

use super::observation::{Moment, Observation, Work};
use crate::yard::branch::Branch;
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

/// Keeps the runs a call is about to start by the call, and gives whether it did: not where another
/// hook of the call kept its own, or where nothing can be kept, and then none starts.
pub type Keep<'a> = &'a dyn Fn(&str, &Started) -> bool;

/// The runs a call started.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Started {
    /// The Yard Log that holds them, which stays theirs wherever the agent works and whatever is
    /// checked out by the call's end. An earlier `loft` kept none: it is then the one the agent
    /// works on as the call ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    log: Option<Log>,
    runs: Vec<String>,
    /// The call's end, where Yard Log has yet to take it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<End>,
}

/// A Yard Log, by the top of its worktree and its branch.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Log {
    tree: String,
    branch: String,
}

/// How a call ended: when, in seconds of Unix time, and with which exit code.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
struct End {
    at: u64,
    exit: i64,
}

impl Started {
    /// Records in Yard Log that the runs ended as `end` says, and gives whether nothing of it is
    /// left to record. The Yard Log of runs kept with none is the one `agent` works on from `dir`.
    fn ends(&self, end: End, (agent, dir): (&Agent, &str)) -> bool {
        let runs: Vec<_> = self.runs.iter().filter_map(|run| run_key(run)).collect();
        let at = Time::from_unix_seconds(end.at).ok();
        let Some(at) = at.filter(|_| !runs.is_empty()) else {
            return true;
        };
        let branch = match &self.log {
            Some(log) => Branch::on(Path::new(&log.tree), &log.branch),
            None => branch_of(Path::new(dir), agent),
        };
        branch.is_some_and(|branch| ended(&branch, agent, &runs, (at, end.exit)).unwrap_or(false))
    }
}

/// The runs of declared checks that are under way, or whose end Yard Log has yet to take, by the
/// call that started them, oldest first.
#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Runs(Vec<(String, Started)>);

impl<'de> Deserialize<'de> for Runs {
    /// Reads each call with its runs, or, as an earlier `loft` kept them for Codex, each run's key
    /// apart with the call that started it.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Kept {
            Call(Started),
            Run(String),
        }
        let mut runs = Self::default();
        for (call, kept) in Vec::<(String, Kept)>::deserialize(deserializer)? {
            match kept {
                Kept::Call(started) => runs.0.push((call, started)),
                Kept::Run(run) => runs.adopt(&call, vec![run]),
            }
        }
        Ok(runs)
    }
}

/// What the runs of calls came to as a hook was read, by the call: what is still kept of them, if
/// anything.
pub type Settled = Vec<(String, Option<Started>)>;

impl Runs {
    pub fn of(&self, call: &str) -> Option<&Started> {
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

    /// Keeps the runs `started` by `call`, and gives whether it did: not where it keeps some of it.
    pub fn keep_first(&mut self, call: &str, started: &Started) -> bool {
        let first = self.of(call).is_none();
        if first {
            self.keep(call, started.clone());
        }
        first
    }

    /// Keeps `runs`, by their keys, beside those `call` started, as an earlier `loft` kept them.
    pub fn adopt(&mut self, call: &str, runs: Vec<String>) {
        if let Some((_, started)) = self.0.iter_mut().find(|(kept, _)| kept == call) {
            started.runs.extend(runs);
            return;
        }
        let started = Started {
            log: None,
            runs,
            end: None,
        };
        self.keep(call, started);
    }

    /// Keeps of each call what it `settled` to, unless another hook settled it meanwhile.
    pub fn settle(&mut self, settled: Settled) {
        for (call, left) in settled {
            let Some(at) = self.0.iter().position(|(kept, _)| *kept == call) else {
                continue;
            };
            match left {
                Some(left) => self.0[at].1 = left,
                None => drop(self.0.remove(at)),
            }
        }
    }

    /// Parts the runs from the calls that started them, whose ids are other calls' from now on. One
    /// whose end Yard Log has yet to take waits on under its own key, and any other has no end to come.
    pub fn part(&mut self) {
        self.0
            .retain_mut(|(call, started)| match started.runs.first() {
                Some(own) if started.end.is_some() => {
                    call.clone_from(own);
                    true
                }
                _ => false,
            });
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Records the start of the runs that the shell call `call` of `agent`, which nothing refuses, makes as
/// it sets out to do `work`. Where the adapter has a way to `keep` them, they are kept by it, and else
/// in what this gives.
pub fn start(
    observation: &Observation,
    agent: &Agent,
    (call, work): (&str, &Work),
    keep: Option<Keep>,
) -> Option<Begun> {
    let command = work.command_line()?;
    let dir = observation.scene.dir();
    let branch = branch_of(Path::new(dir), agent)?;
    let of = |runs: &[(RunKey, String)]| Started {
        log: Some(Log {
            tree: branch.tree().display().to_string(),
            branch: branch.store.branch().to_owned(),
        }),
        runs: runs.iter().map(|(run, _)| run.to_string()).collect(),
        end: None,
    };
    let kept = |runs: &[_]| keep.is_none_or(|keep| keep(call, &of(runs)));
    match started(&branch, agent, command, kept) {
        Shell::Runs(_) if keep.is_some() => None,
        Shell::Runs(started) => Some(Begun::Runs(of(&started.runs))),
        Shell::Unchecked => {
            let at = observation.at.or_else(|| now().ok())?;
            let event = shell_event(agent, dir, work.commands(), at);
            Some(Begun::Unchecked(event))
        }
        Shell::Outside => None,
    }
}

/// Records the end of the runs `under_way` that the call which `observation` ends made, where the host
/// supplied the exit code it finished with, and each end that Yard Log could not take before: what
/// each of those calls comes to. `agent` is who acts, as far as the session knows.
pub fn settle(observation: &Observation, agent: &Agent, under_way: &Runs) -> Settled {
    let (over, exit) = match &observation.moment {
        Moment::ToolEnd(tool, ended) => (tool.call(), ended.exit),
        _ => (None, None),
    };
    let working = (agent, observation.scene.dir());
    let mut settled = Settled::new();
    for (call, started) in &under_way.0 {
        let is_over = over == Some(call);
        let end = started.end.or_else(|| {
            let exit = exit.filter(|_| is_over)?;
            let at = observation.at.or_else(|| now().ok())?.unix_seconds();
            Some(End { at, exit })
        });
        if is_over || end.is_some() {
            let waits = end.filter(|end| !started.ends(*end, working));
            let left = waits.map(|end| Started {
                end: Some(end),
                ..started.clone()
            });
            settled.push((call.clone(), left));
        }
    }
    settled
}

#[cfg(test)]
mod tests {
    use super::{End, KEPT, Runs, Started};

    fn started(run: &str) -> Started {
        Started {
            log: None,
            runs: vec![run.to_owned()],
            end: None,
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
        runs.settle(vec![("one".to_owned(), None)]);
        assert_eq!(of(&runs, "one"), None);
        assert_eq!(of(&runs, "other"), Some("second"));
    }

    #[test]
    fn runs_parted_from_their_calls_answer_to_no_call_and_only_an_end_that_waits_is_kept() {
        let mut runs = Runs::default();
        runs.keep("one", started("first"));
        let end = Some(End { at: 1, exit: 0 });
        runs.keep(
            "two",
            Started {
                end,
                ..started("second")
            },
        );
        runs.part();
        assert_eq!((of(&runs, "one"), of(&runs, "two")), (None, None));
        assert_eq!(of(&runs, "second"), Some("second"));
        assert_eq!(runs.0.len(), 1);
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

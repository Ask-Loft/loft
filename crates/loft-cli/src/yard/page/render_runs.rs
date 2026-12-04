//! The runs of an Assembly's stage as a read gives them (the Feature "Record an Assembly's
//! checks"): each with its key, the check as declared, the Act of its start, its end, exit code
//! and how long it ran, how it stands and its summary. A run with no end reads as interrupted once
//! its agent's session stopped, as this machine last heard it, or once the Assembly was paused.

use serde_json::{Value, json};
use yardlog::assembly::checks::state;
use yardlog::log::Run;
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::Home;

use super::render::act;
use super::sessions::{Heard, standing_heard, stopped};

/// What a read knows of the machine to tell a run with no end running from one interrupted: the
/// time now, this machine's records of its sessions, and since when the Assembly reads as paused
/// by an interruption.
pub struct Liveness {
    now: Option<Time>,
    heard: Option<Heard>,
    interrupted: Option<Time>,
}

impl Liveness {
    /// As this machine knows it for the Yard Log `log`, read only where one of its runs has no
    /// end.
    pub fn of(log: &YardLog) -> Self {
        let open = (log.stages.iter())
            .flat_map(|file| &file.runs)
            .any(|run| run.end.is_none());
        if !open {
            return Self {
                now: None,
                heard: None,
                interrupted: None,
            };
        }
        Self {
            now: crate::yard::now().ok(),
            heard: Home::from_env().map(|home| Heard::read(&home)),
            interrupted: standing_heard(log, false).and_then(|standing| standing.interrupted),
        }
    }

    /// Whether `agent`'s session has stopped; one this machine cannot tell of has not.
    fn stopped(&self, agent: &Agent) -> bool {
        let (Some(now), Some(heard)) = (self.now, &self.heard) else {
            return false;
        };
        stopped(heard.agents(std::iter::once(agent))[0], now)
    }
}

/// Whether `run` of `log` started or ended after the revision `since`.
pub fn changed_after(log: &YardLog, run: &Run, since: u64) -> bool {
    run.act.revision > since
        || run.end.as_ref().is_some_and(|end| {
            (log.root.acts.iter()).any(|act| act.revision > since && act.at == end.at)
        })
}

/// The runs `runs` of a stage of `log`, as `liveness` tells them apart.
pub fn of(log: &YardLog, runs: &[Run], liveness: &Liveness) -> Value {
    let given: Vec<Value> = runs
        .iter()
        .map(|run| {
            let stopped = (run.act.actor.agent()).is_some_and(|agent| liveness.stopped(agent));
            let state = state(log, run, stopped, liveness.interrupted);
            let mut fields = json!({
                "key": run.key.to_string(),
                "check": run.check,
                "started": act(&run.act),
                "state": state.as_str(),
            });
            if let Some(end) = &run.end {
                fields["ended"] = json!(end.at.to_string());
                fields["exit"] = json!(end.exit);
                let seconds = end
                    .at
                    .unix_seconds()
                    .saturating_sub(run.act.at.unix_seconds());
                fields["seconds"] = json!(seconds);
            }
            if let Some(summary) = &run.summary {
                fields["summary"] = json!(summary);
            }
            fields
        })
        .collect();
    Value::Array(given)
}

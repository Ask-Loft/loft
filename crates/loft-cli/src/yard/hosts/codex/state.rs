//! Machine-local adapter state, atomically replaced under a per-session lock.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use loft_ports::lock::Locked;
use loft_ports::sync::replace_synced;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Result;
use crate::yard::session::codex_files::{self, STATE};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub events: Vec<Value>,
    pub dropped: u64,
    pub in_flight: Vec<Value>,
    pub in_flight_dropped: u64,
    pub planning: Option<bool>,
    pub stopped: bool,
    pub page_warning: Option<String>,
    pub warned_port: Option<u16>,
    pub subagents: BTreeMap<String, String>,
    /// Each agent's last answer, by its agent id or `main`: whether `spec/` held a change.
    pub spec: BTreeMap<String, bool>,
    pub ended_tasks: BTreeSet<String>,
    /// Whether an event of the session carried the adapter's descriptor yet.
    pub described: bool,
    pub usage: Usage,
    /// The turn the guards kept going once, so that its next end goes through.
    pub kept_turn: Option<String>,
    /// The breaches the guards told of as a turn ended, which Codex's `Stop` output cannot hand
    /// to the model, kept for the context of the next prompt.
    pub told: Vec<String>,
    /// What was kept before each watched shell call, by the call, oldest first.
    pub heads: Vec<(String, crate::yard::session::guard::Before)>,
    /// The key of the run of a declared check each shell call started, by the call, oldest
    /// first.
    pub runs: Vec<(String, String)>,
    pub notifications: super::notification_state::Ledger,
}

impl State {
    pub fn keep(&mut self, events: Vec<Value>) {
        self.events.extend(events);
        self.trim();
    }

    pub fn trim(&mut self) {
        let over = self.events.len().saturating_sub(1000);
        self.events.drain(..over);
        self.dropped += over as u64;
    }
}

/// What the adapter keeps of each thread's token usage: its turn under way and the last counts
/// it reported.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub active: BTreeMap<String, Active>,
    pub cursors: BTreeMap<String, Cursor>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Active {
    pub session: String,
    pub agent: Option<(String, String)>,
    pub turn: String,
    pub dir: String,
    pub model: String,
    pub ended: bool,
    pub source: Source,
    pub gap: bool,
    /// An unusable completion matters only if hooks end up covering this turn.
    #[serde(default)]
    pub incomplete_hook: bool,
    /// Digests only. Keep them through delivery until the turn ends.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub requests: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cursor {
    pub generation: u64,
    pub snapshot: Counters,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Counters {
    pub input: u64,
    pub cached: u64,
    pub write: Option<u64>,
    pub output: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Pending,
    /// The initial subscription failed. Either source may still cover the turn.
    Waiting,
    /// Listening, but no request has selected either source yet.
    Subscribed,
    /// Listening again after missing part of an undecided turn.
    Recovering,
    Hook,
    Available,
    /// A selected socket disconnected. Older workers also used this for an
    /// initial failure, so preserve socket ownership for those saved turns.
    Unavailable,
}

impl Source {
    pub fn socket(self) -> bool {
        matches!(self, Self::Available | Self::Unavailable)
    }

    pub fn unselected(self) -> bool {
        self != Self::Hook && !self.socket()
    }
}

pub struct Files(pub PathBuf);

impl Files {
    /// The state files of the Codex session `session`.
    pub fn of_session(session: &str) -> Result<Self> {
        codex_files::session_dir(session).map(Self)
    }

    pub fn lock(&self) -> Result<Locked> {
        codex_files::lock(&self.0)
    }

    pub fn read(&self) -> Result<State> {
        codex_files::read(&self.0)
    }

    /// Looks at the state under the session lock.
    pub fn peek<R>(&self, look: impl FnOnce(State) -> R) -> Result<R> {
        let _locked = self.lock()?;
        Ok(look(self.read()?))
    }

    /// Changes the state under the session lock, and writes it only where the change left it
    /// different. A change that fails writes nothing.
    pub fn update<R>(&self, change: impl FnOnce(&mut State) -> Result<R>) -> Result<R> {
        let _locked = self.lock()?;
        let mut state = self.read()?;
        let before = state.clone();
        let result = change(&mut state)?;
        if state != before {
            self.write(&state)?;
        }
        Ok(result)
    }

    pub fn write(&self, state: &State) -> Result<()> {
        fs::create_dir_all(&self.0).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(state).map_err(|e| e.to_string())?;
        replace_synced(&self.0.join(STATE), &bytes, true).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{Files, State};
    use serde_json::json;

    #[test]
    fn a_codex_state_update_writes_only_a_changed_state() {
        let root = std::env::temp_dir().join(format!("codex-update-{}", uuid::Uuid::new_v4()));
        let files = Files(root.clone());
        assert!(!files.update(|state| Ok(state.stopped)).unwrap());
        assert!(!root.join("state.json").exists());
        files
            .update(|state| {
                state.stopped = true;
                Ok(())
            })
            .unwrap();
        assert!(files.peek(|state| state.stopped).unwrap());
        assert!(root.join("state.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_guards_read_the_events_the_adapter_state_still_holds() {
        let root = std::env::temp_dir().join(format!("codex-held-{}", uuid::Uuid::new_v4()));
        let files = Files(root.clone());
        files
            .update(|state| {
                state.in_flight = vec![json!({"n": 1})];
                state.keep(vec![json!({"n": 2}), json!({"n": 3})]);
                state.stopped = true;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            crate::yard::session::codex_files::held_in(&root),
            (
                vec![json!({"n": 1})],
                vec![json!({"n": 2}), json!({"n": 3})]
            )
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_codex_outbox_drops_the_oldest_events_past_its_limit() {
        let mut state = State::default();
        state.keep((0..1003).map(|n| json!({"n":n})).collect());
        assert_eq!(state.events.len(), 1000);
        assert_eq!(state.events[0]["n"], 3);
        assert_eq!(state.dropped, 3);
    }
}

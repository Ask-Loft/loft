//! Machine-local adapter state, atomically replaced under a per-session lock.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use loft_ports::sync::{read_if_present, replace_synced};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yardlog_store::home::Home;
use yardlog_store::lock::{self, Locked};

use super::Result;
use super::translate::Hook;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub events: Vec<Value>,
    pub dropped: u64,
    pub in_flight: Vec<Value>,
    pub in_flight_dropped: u64,
    pub planning: Option<bool>,
    pub stopped: bool,
    pub subagents: BTreeMap<String, String>,
    /// Each agent's last answer, by its agent id or `main`: whether `spec/` held a change.
    pub spec: BTreeMap<String, bool>,
    pub ended_tasks: BTreeSet<String>,
    /// Whether an event of the session carried the adapter's descriptor yet.
    pub described: bool,
    pub usage: super::usage::Usage,
    /// The turn the guards kept going once, so that its next end goes through.
    pub kept_turn: Option<String>,
    /// The breaches the guards told of as a turn ended, which Codex's `Stop` output cannot hand
    /// to the model, kept for the context of the next prompt.
    pub told: Vec<String>,
    /// What was kept before each watched shell call, by the call, oldest first.
    pub heads: Vec<(String, crate::yard::guard::Before)>,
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

/// The file of a session's adapter state, in its directory.
pub const STATE: &str = "state.json";

pub struct Files(pub PathBuf);

impl Files {
    pub fn of(hook: &Hook) -> Result<Self> {
        Self::of_session(hook.session())
    }

    /// The state files of the Codex session `session`.
    pub fn of_session(session: &str) -> Result<Self> {
        let root = std::env::var_os("PLUGIN_DATA")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| Home::from_env().map(|home| home.dir().join("codex")))
            .ok_or("no machine home for the Codex adapter")?;
        if !root.is_absolute() {
            return Err("PLUGIN_DATA must be an absolute directory".to_owned());
        }
        Ok(Self(root.join(session)))
    }

    pub fn lock(&self) -> Result<Locked> {
        lock::lock(&self.0.join("state.lock")).map_err(|error| error.to_string())
    }

    pub fn read(&self) -> Result<State> {
        read_if_present(&self.0.join(STATE))
            .map_err(|e| e.to_string())?
            .map_or_else(
                || Ok(State::default()),
                |bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            )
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
    fn the_codex_outbox_drops_the_oldest_events_past_its_limit() {
        let mut state = State::default();
        state.keep((0..1003).map(|n| json!({"n":n})).collect());
        assert_eq!(state.events.len(), 1000);
        assert_eq!(state.events[0]["n"], 3);
        assert_eq!(state.dropped, 3);
    }
}

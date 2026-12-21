//! Machine-local adapter state, atomically replaced under a per-session lock.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;

use loft_ports::lock::Locked;
use serde::{Deserialize, Serialize};
use yardlog_store::home::Home;

use super::Result;
use crate::yard::hosts::outbox::Outbox;
use crate::yard::hosts::translator::Activity;
use crate::yard::session::adapter_state;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The events yet to be posted, their fields beside the adapter's own.
    #[serde(flatten)]
    pub outbox: Outbox,
    /// What the Yard translator keeps of the session, its fields beside the adapter's own.
    #[serde(flatten)]
    pub activity: Activity,
    pub stopped: bool,
    pub page_warning: Option<String>,
    pub warned_port: Option<u16>,
    pub ended_tasks: BTreeSet<String>,
    pub usage: Usage,
    pub notifications: super::notification_state::Ledger,
}

impl Deref for State {
    type Target = Outbox;

    fn deref(&self) -> &Outbox {
        &self.outbox
    }
}

impl DerefMut for State {
    fn deref_mut(&mut self) -> &mut Outbox {
        &mut self.outbox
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

/// The directory of the Codex session `session`: under `PLUGIN_DATA`, or else `codex/` in the
/// machine's home.
///
/// # Errors
///
/// There is no machine home, or `PLUGIN_DATA` is not an absolute directory.
pub fn session_dir(session: &str) -> Result<PathBuf> {
    let root = std::env::var_os("PLUGIN_DATA")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| Home::from_env().map(|home| home.dir().join(super::HOST)))
        .ok_or("no machine home for the Codex adapter")?;
    if !root.is_absolute() {
        return Err("PLUGIN_DATA must be an absolute directory".to_owned());
    }
    Ok(root.join(session))
}

pub struct Files(pub PathBuf);

impl Files {
    /// The state files of the Codex session `session`.
    pub fn of_session(session: &str) -> Result<Self> {
        session_dir(session).map(Self)
    }

    pub fn lock(&self) -> Result<Locked> {
        adapter_state::lock(&self.0)
    }

    pub fn read(&self) -> Result<State> {
        adapter_state::read(&self.0)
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
        adapter_state::write(&self.0, state)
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
            crate::yard::session::adapter_state::held_in(&root),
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

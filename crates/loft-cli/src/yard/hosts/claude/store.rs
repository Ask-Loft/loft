//! What the Claude Yard hook keeps on the machine between hooks, in `~/.yard/claude/`: each file
//! one JSON object, changed under the directory's lock and replaced whole, and never anything
//! under the working tree.

use std::fs;
use std::path::{Path, PathBuf};

use loft_ports::lock;
use loft_ports::sync::{read_if_present, replace_synced};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use yardlog_store::home::Home;

/// The sessions handed on by the Claude Code process that ended them, by its process id.
pub const HANDOFFS: &str = "handoffs.json";

/// The directory of what the Yard translator keeps of each session between the command hooks:
/// one file for each session, named by its id, which the session's end removes. It holds the
/// session's plan mode, each agent's last answer to whether `spec/` holds a change, the commits
/// checked out before its watched shell calls, the runs of declared checks they started, its edits
/// under `spec/` and the refused sign-ins it was told of.
pub const ACTIVITY: &str = "activity";

/// The directory of what the translator keeps of each session's observations from the Loft
/// mod: one file for each session, named by its id, of the events each observation came to, so
/// that a batch sent again comes to the same events, and whether the session is served.
pub const OBSERVED: &str = "observed";

/// `~/.yard/claude/`, where a home is known.
pub struct Store(PathBuf);

impl Store {
    pub fn of_home() -> Option<Self> {
        Home::from_env().map(|home| Self(home.dir().join("claude")))
    }

    /// The path of `file` in the directory.
    pub fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }

    /// Whether `file` is there.
    pub fn holds(&self, file: &str) -> bool {
        self.0.join(file).is_file()
    }

    /// The object of `file` as it is, read without the lock and written by nothing; empty where
    /// there is none.
    pub fn peek(&self, file: &str) -> Map<String, Value> {
        Self::peek_at(&self.0.join(file))
    }

    /// Changes the object of `file` under the lock, and writes it only where the change left it
    /// different; what `change` gives.
    pub fn update<R>(
        &self,
        file: &str,
        change: impl FnOnce(&mut Map<String, Value>) -> R,
    ) -> Result<R, String> {
        self.change(&self.0.join(file), change)
    }

    /// The file of `session` in the directory `dir`, such as [`ACTIVITY`].
    pub fn of_session(&self, dir: &str, session: &str) -> PathBuf {
        self.0.join(dir).join(format!("{session}.json"))
    }

    /// What `path` holds as it is, read without the lock; the default where it holds nothing
    /// that reads as a `T`.
    pub fn peek_at<T: DeserializeOwned + Default>(path: &Path) -> T {
        let held = read_if_present(path).ok().flatten();
        held.and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Changes what `path` holds under the lock, from the default where it holds nothing that
    /// reads as a `T`, and writes it only where the change left it different; what `change`
    /// gives.
    pub fn change<T, R>(&self, path: &Path, change: impl FnOnce(&mut T) -> R) -> Result<R, String>
    where
        T: DeserializeOwned + Serialize + Default,
    {
        let dir = path.parent().unwrap_or(&self.0);
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        self.locked(|| Self::changed(path, change))?
    }

    /// What `work` gives, run under the directory's lock, which every change of it takes.
    pub fn locked<R>(&self, work: impl FnOnce() -> R) -> Result<R, String> {
        fs::create_dir_all(&self.0).map_err(|error| error.to_string())?;
        let _locked = lock::lock(&self.0.join("lock")).map_err(|error| error.to_string())?;
        Ok(work())
    }

    /// [`Self::change`] under the lock the caller holds.
    fn changed<T, R>(path: &Path, change: impl FnOnce(&mut T) -> R) -> Result<R, String>
    where
        T: DeserializeOwned + Serialize + Default,
    {
        let held = read_if_present(path).map_err(|error| error.to_string())?;
        let before = held
            .as_deref()
            .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
        let mut value: T = before
            .as_ref()
            .and_then(|value| T::deserialize(value).ok())
            .unwrap_or_default();
        let result = change(&mut value);
        let after = serde_json::to_value(&value).map_err(|error| error.to_string())?;
        if before.as_ref() != Some(&after) {
            Self::save(path, &after)?;
        }
        Ok(result)
    }

    /// Replaces what `path` holds with `value`, under the lock the caller holds.
    pub fn save(path: &Path, value: &impl Serialize) -> Result<(), String> {
        let bytes = crate::yard::home_json::bytes(value);
        replace_synced(path, &bytes, true).map_err(|error| error.to_string())
    }
}

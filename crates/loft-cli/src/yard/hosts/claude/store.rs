//! What the Claude Yard hook keeps on the machine between hooks, in `~/.yard/claude/`: each file
//! one JSON object, changed under the directory's lock and replaced whole, and never anything
//! under the working tree.

use std::fs;
use std::path::PathBuf;

use loft_ports::sync::{read_if_present, replace_synced};
use serde_json::{Map, Value};
use yardlog_store::home::Home;
use yardlog_store::lock;

/// The sessions handed on by the Claude Code process that ended them, by its process id.
pub const HANDOFFS: &str = "handoffs.json";

/// Each session's last permission mode, whether it is `plan`, by its session id.
pub const MODES: &str = "modes.json";

/// The directory of the commits checked out before shell calls: one file for each call, under a
/// directory for its session, which lasts only from the call's start to its end and so is
/// written without the lock and without syncing.
pub const HEADS: &str = "heads";

/// The directory of the runs of declared checks that shell calls started: one file for each call
/// that holds its run's key, under a directory for its session, kept as [`HEADS`] is.
pub const RUNS: &str = "runs";

/// Each agent's last answer to whether `spec/` holds a change, by its session and agent id.
pub const SPEC: &str = "spec.json";

/// `name` as one file name: every character but a letter, a digit, `-` and `_` replaced by `_`.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// `~/.yard/claude/`, where a home is known.
pub struct Store(PathBuf);

impl Store {
    pub fn of_home() -> Option<Self> {
        Home::from_env().map(|home| Self(home.dir().join("claude")))
    }

    /// The file of the call `call` of `session` in the directory `dir` of one file per call, such
    /// as [`HEADS`] or [`RUNS`].
    pub fn call_file(&self, dir: &str, session: &str, call: &str) -> PathBuf {
        self.0
            .join(dir)
            .join(file_name(session))
            .join(file_name(call))
    }

    /// Forgets the files of the calls of `session` in the directory `dir` of one file per call.
    pub fn forget_session(&self, dir: &str, session: &str) {
        let _ = fs::remove_dir_all(self.0.join(dir).join(file_name(session)));
    }

    /// Whether `file` is there.
    pub fn holds(&self, file: &str) -> bool {
        self.0.join(file).is_file()
    }

    /// The object of `file` as it is, read without the lock and written by nothing; empty where
    /// there is none.
    pub fn peek(&self, file: &str) -> Map<String, Value> {
        match read_if_present(&self.0.join(file))
            .ok()
            .flatten()
            .as_deref()
            .map(serde_json::from_slice::<Value>)
        {
            Some(Ok(Value::Object(map))) => map,
            _ => Map::new(),
        }
    }

    /// Changes the object of `file` under the lock, and writes it only where the change left it
    /// different; what `change` gives.
    pub fn update<R>(
        &self,
        file: &str,
        change: impl FnOnce(&mut Map<String, Value>) -> R,
    ) -> Result<R, String> {
        fs::create_dir_all(&self.0).map_err(|error| error.to_string())?;
        let _locked = lock::lock(&self.0.join("lock")).map_err(|error| error.to_string())?;
        let path = self.0.join(file);
        let held = read_if_present(&path).map_err(|error| error.to_string())?;
        let mut map = match held.as_deref().map(serde_json::from_slice::<Value>) {
            Some(Ok(Value::Object(map))) => map,
            _ => Map::new(),
        };
        let before = map.clone();
        let result = change(&mut map);
        if map != before {
            let bytes = crate::yard::home_json::bytes(&map);
            replace_synced(&path, &bytes, true).map_err(|error| error.to_string())?;
        }
        Ok(result)
    }
}

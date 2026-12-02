//! Where the Codex adapter keeps each session's files, and the events they still hold: the
//! adapter reads and writes the whole state there, and the guards, which replay a session's
//! modes, read only the events the adapter has yet to post.

use std::path::{Path, PathBuf};

use loft_ports::sync::read_if_present;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use yardlog::Agent;
use yardlog_store::home::Home;
use yardlog_store::lock::{self, Locked};

/// The host the Codex adapter records its agents under.
pub const HOST: &str = "codex";

/// The file of a session's adapter state, in its directory.
pub const STATE: &str = "state.json";

/// The lock a session's adapter state is read and written under, in its directory.
const LOCK: &str = "state.lock";

/// The directory of the Codex session `session`: under `PLUGIN_DATA`, or else `codex/` in the
/// machine's home.
///
/// # Errors
///
/// There is no machine home, or `PLUGIN_DATA` is not an absolute directory.
pub fn session_dir(session: &str) -> Result<PathBuf, String> {
    let root = std::env::var_os("PLUGIN_DATA")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| Home::from_env().map(|home| home.dir().join("codex")))
        .ok_or("no machine home for the Codex adapter")?;
    if !root.is_absolute() {
        return Err("PLUGIN_DATA must be an absolute directory".to_owned());
    }
    Ok(root.join(session))
}

/// Takes the lock of the session state in `dir`.
///
/// # Errors
///
/// The lock cannot be taken.
pub fn lock(dir: &Path) -> Result<Locked, String> {
    lock::lock(&dir.join(LOCK)).map_err(|error| error.to_string())
}

/// The session state in `dir`, or as much of it as `T` reads: its default where there is none.
///
/// # Errors
///
/// The state cannot be read, or does not read as `T`.
pub fn read<T: DeserializeOwned + Default>(dir: &Path) -> Result<T, String> {
    read_if_present(&dir.join(STATE))
        .map_err(|e| e.to_string())?
        .map_or_else(
            || Ok(T::default()),
            |bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        )
}

/// The events of a session's state that are still to be posted.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Held {
    in_flight: Vec<Value>,
    events: Vec<Value>,
}

/// The events the state of `agent`'s Codex session still holds, each oldest first: the batch
/// being posted, which the page server may already keep, and those waiting; none for an agent of
/// another host, or where the state cannot be read.
pub fn held(agent: &Agent) -> (Vec<Value>, Vec<Value>) {
    if agent.host != HOST {
        return (Vec::new(), Vec::new());
    }
    session_dir(&agent.session).map_or_else(|_| (Vec::new(), Vec::new()), |dir| held_in(&dir))
}

/// The events the session state in `dir` still holds, as [`held`] gives them; none where the
/// state cannot be read.
pub fn held_in(dir: &Path) -> (Vec<Value>, Vec<Value>) {
    let locked_read = || -> Result<Held, String> {
        let _locked = lock(dir)?;
        read::<Held>(dir)
    };
    let held = locked_read().unwrap_or_default();
    (held.in_flight, held.events)
}

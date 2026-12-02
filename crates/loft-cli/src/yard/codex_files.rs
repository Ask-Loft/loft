//! Where the Codex adapter keeps each session's files, and the events they still hold: the
//! adapter reads and writes the whole state there, and the guards, which replay a session's
//! modes, read only the events the adapter has yet to post.

use std::path::PathBuf;

use loft_ports::sync::read_if_present;
use serde::Deserialize;
use serde_json::Value;
use yardlog::Agent;
use yardlog_store::home::Home;
use yardlog_store::lock;

/// The host the Codex adapter records its agents under.
pub const HOST: &str = "codex";

/// The file of a session's adapter state, in its directory.
pub const STATE: &str = "state.json";

/// The lock a session's adapter state is read and written under, in its directory.
pub const LOCK: &str = "state.lock";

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
    let read = || -> Option<Held> {
        let dir = session_dir(&agent.session).ok()?;
        let _locked = lock::lock(&dir.join(LOCK)).ok()?;
        match read_if_present(&dir.join(STATE)).ok()? {
            Some(bytes) => serde_json::from_slice(&bytes).ok(),
            None => Some(Held::default()),
        }
    };
    let held = read().unwrap_or_default();
    (held.in_flight, held.events)
}

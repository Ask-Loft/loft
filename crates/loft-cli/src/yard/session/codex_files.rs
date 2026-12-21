//! Where the Codex adapter keeps each session's state, for the adapter, which reads and writes the
//! whole of it, and the guards of a command, which read the events it still holds.

use std::path::PathBuf;

use serde_json::Value;
use yardlog_store::home::Home;

use super::adapter_state::held_in;

/// The host the Codex adapter records its agents under.
pub const HOST: &str = "codex";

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

/// The events the state of the Codex session `session` still holds, as [`held_in`] gives them;
/// none where the state cannot be read.
pub fn held_of(session: &str) -> (Vec<Value>, Vec<Value>) {
    session_dir(session).map_or_else(|_| (Vec::new(), Vec::new()), |dir| held_in(&dir))
}

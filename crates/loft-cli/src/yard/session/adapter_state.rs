//! The state an adapter keeps of one session between its hooks, in a directory of its own: one
//! JSON file, replaced whole, read and changed under the session's lock. The guards, which replay
//! a session's modes, read of it only the events the adapter has yet to post.

use std::fs;
use std::path::Path;

use loft_ports::lock::{self, Locked};
use loft_ports::sync::{read_if_present, replace_synced};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The file of a session's adapter state, in its directory.
pub const STATE: &str = "state.json";

/// The lock a session's adapter state is read and written under, in its directory.
pub const LOCK: &str = "state.lock";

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

/// The session state in `dir` as [`read`] gives it, or, where it does not read as `T`, as much of
/// it as does: each of its fields that `T` reads by itself, and none where it holds none. A state
/// that cannot be read at all is not taken for one that is malformed. Gives with it whether it
/// read whole, as what is stored.
///
/// # Errors
///
/// The state cannot be read.
pub fn recovered<T: DeserializeOwned + Default>(dir: &Path) -> Result<(T, bool), String> {
    let Some(bytes) = read_if_present(&dir.join(STATE)).map_err(|e| e.to_string())? else {
        return Ok((T::default(), true));
    };
    if let Ok(state) = serde_json::from_slice(&bytes) {
        return Ok((state, true));
    }
    let fields: Map<String, Value> = serde_json::from_slice(&bytes).unwrap_or_default();
    let alone = |(name, value): (&String, &Value)| {
        let field = Map::from_iter([(name.clone(), value.clone())]);
        T::deserialize(Value::Object(field.clone())).map(|_| field)
    };
    let sound: Map<String, Value> = fields.iter().flat_map(alone).flatten().collect();
    let state = T::deserialize(Value::Object(sound)).unwrap_or_default();
    Ok((state, false))
}

/// Replaces the session state in `dir` with `state`.
///
/// # Errors
///
/// The state cannot be written.
pub fn write(dir: &Path, state: &impl Serialize) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(state).map_err(|e| e.to_string())?;
    replace_synced(&dir.join(STATE), &bytes, true).map_err(|e| e.to_string())
}

/// The events of a session's state that are still to be posted.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Held {
    in_flight: Vec<Value>,
    events: Vec<Value>,
}

/// The events the session state in `dir` still holds, each oldest first: the batch being posted,
/// which the page server may already keep, and those waiting; none where the state cannot be
/// read.
pub fn held_in(dir: &Path) -> (Vec<Value>, Vec<Value>) {
    let locked_read = || -> Result<Held, String> {
        let _locked = lock(dir)?;
        read::<Held>(dir)
    };
    let held = locked_read().unwrap_or_default();
    (held.in_flight, held.events)
}

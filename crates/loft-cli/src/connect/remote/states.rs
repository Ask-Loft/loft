//! A published state as the remote serves it under `states/<sequence>`: its files under `spec/`
//! and its lock. Pull, publish and `loft interface` take states through it, from the document's own
//! remote and from another document's: [`state`] verifies the files against the lock, and
//! [`files_of`] gives them as they come.

use loftspec::change::publish::Lock;
use loftspec::codec::Files;

use super::{Client, RemoteError, files, history};
use crate::escaped::Escaped;

/// Why a published state could not be taken.
#[derive(Debug)]
pub enum StateError {
    /// The remote holds no published state of the sequence.
    Missing,
    /// The remote could not be reached, or refused the call.
    Remote(RemoteError),
    /// The remote gave a state that does not read, or that disagrees with its lock.
    Disagrees(String),
}

/// The published state of `sequence` at the remote `client` reaches: its files under `spec/` and
/// its lock, which they verify against.
///
/// # Errors
///
/// The remote holds no such state, cannot be reached or refuses the call, or gives a state whose
/// lock does not read or does not agree with its files and its sequence.
pub fn state(client: &Client, sequence: u64) -> Result<(Files, Lock), StateError> {
    let state = client.get(&format!("states/{sequence}")).map_err(|error| {
        match error.refusal("not_found") {
            Some(_) => StateError::Missing,
            None => StateError::Remote(error),
        }
    })?;
    let lock = Lock::read(state["lock"].to_string().as_bytes()).map_err(|error| {
        StateError::Disagrees(format!(
            "the lock of publish sequence {sequence} does not read: {}",
            Escaped(&error.to_string())
        ))
    })?;
    let files = files::read(&state["files"], "gave").map_err(StateError::Disagrees)?;
    if lock.publish_sequence.get() != sequence || !history::verifies(&files, &lock) {
        return Err(StateError::Disagrees(format!(
            "the state the remote gave as publish sequence {sequence} does not agree with its \
             lock"
        )));
    }
    Ok((files, lock))
}

/// The files of the published state that `lock` names, as the remote gives them. No file is read or
/// verified, so the state may be one that an older `loft` published and this one no longer reads.
///
/// # Errors
///
/// The remote holds no state of the lock's publish sequence and state root, cannot be reached,
/// refuses the call, or gives no files, one without its path or text, or one outside `spec/`.
pub fn files_of(client: &Client, lock: &Lock) -> Result<Files, RemoteError> {
    let sequence = lock.publish_sequence.get();
    let missing = || RemoteError::StateNotHeld {
        sequence,
        state_root: lock.state_root.to_string(),
    };
    let state = client.get(&format!("states/{sequence}")).map_err(|error| {
        match error.refusal("not_found") {
            Some(_) => missing(),
            None => error,
        }
    })?;
    if state["lock"]["stateRoot"] != lock.state_root.to_string() {
        return Err(missing());
    }
    let unreadable = |reason: String| RemoteError::Unreadable {
        address: client.address().to_owned(),
        what: "published state",
        reason: Some(reason),
    };
    let files = files::read(&state["files"], "gave").map_err(unreadable)?;
    if files.is_empty() {
        return Err(unreadable("the remote gave no files".to_owned()));
    }
    Ok(files)
}

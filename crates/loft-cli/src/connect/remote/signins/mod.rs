//! The person's sign-ins, kept in `loft/remotes.json` under the user's configuration directory,
//! or in the file a test names: a JSON object whose `remotes` maps each remote's address to its
//! sign-in. The file is written whole, with permission for its owner alone, through a file beside
//! it and a rename, and a refresh holds a lock beside it so that two processes never rotate one
//! refresh token at once. A sign-in over companion resources holds an access token for each
//! protected resource alone, and records the resource of each refresh before it is sent, so that
//! a refresh whose answer is lost is repeated first.

#[cfg(test)]
mod fixture;
mod kept;
#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod record_tests;
mod refresh;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Duration;

use loft_ports::lock::{self, Locked};
use loft_ports::sync::{read_if_present, replace_synced};
use serde_json::{Map, Value, json};

use super::{RemoteError, oauth};
use crate::machine::settings;

use kept::Kept;
pub use kept::{Covered, SignIn};

/// The file's name in the configuration directory.
const FILE: &str = "remotes.json";

/// How close to its expiry an access token is refreshed before a call.
const MARGIN: u64 = 5 * 60;

/// The person's `loft/remotes.json`, in the user's configuration directory.
///
/// # Errors
///
/// There is no configuration directory.
pub fn file() -> Result<PathBuf, RemoteError> {
    settings::path(FILE).ok_or_else(|| {
        RemoteError::File("no configuration directory for loft/remotes.json".to_owned())
    })
}

/// Every entry `file` holds, by address, as it was written: none for a file that is missing or
/// does not read. An entry this `loft` does not read is kept as it is when the file is written
/// again.
fn entries(file: &Path) -> Map<String, Value> {
    readable(file).unwrap_or_default()
}

/// The entries of `file`, as [`entries`] gives them, none of them for a missing file; nothing for
/// a file that is there and does not read as a JSON object whose `remotes` is one.
fn readable(file: &Path) -> Option<Map<String, Value>> {
    let Some(bytes) = read_if_present(file).ok()? else {
        return Some(Map::new());
    };
    let mut kept: Value = serde_json::from_slice(&bytes).ok()?;
    match kept.get_mut("remotes")?.take() {
        Value::Object(entries) => Some(entries),
        _ => None,
    }
}

/// Writes `sign_ins` as the whole of `file`, with permission for its owner alone, through a file
/// beside it and a rename. The lock beside it has made the folder.
fn write(file: &Path, sign_ins: &Map<String, Value>) -> Result<(), RemoteError> {
    let bytes = serde_json::to_vec_pretty(&json!({ "remotes": sign_ins }))
        .expect("a JSON value serializes");
    replace_synced(file, &bytes, true).map_err(|error| RemoteError::File(error.to_string()))
}

/// The lock beside `file`, held while it is read and written again: the file's name with
/// `.lock` appended.
fn lock(file: &Path) -> Result<Locked, RemoteError> {
    let mut name = file.as_os_str().to_owned();
    name.push(".lock");
    lock::lock(Path::new(&name)).map_err(|error| RemoteError::File(error.to_string()))
}

/// Keeps `sign_in` for `address` in `file`, in place of any it held for it.
///
/// # Errors
///
/// The file cannot be written.
pub fn save(file: &Path, address: &str, sign_in: &SignIn) -> Result<(), RemoteError> {
    let _lock = lock(file)?;
    let mut sign_ins = entries(file);
    sign_ins.insert(address.to_owned(), json!(sign_in));
    write(file, &sign_ins)
}

/// Forgets the sign-in for `address` in `file`, and says whether it held one. A file that holds
/// none is left as it is, and a missing file is not created.
///
/// # Errors
///
/// The file cannot be written.
pub fn forget(file: &Path, address: &str) -> Result<bool, RemoteError> {
    if !file.exists() {
        return Ok(false);
    }
    let _lock = lock(file)?;
    let mut sign_ins = entries(file);
    if sign_ins.remove(address).is_none() {
        return Ok(false);
    }
    write(file, &sign_ins).map(|()| true)
}

/// The access token for `resource`, or for the remote's own protected resource where it is none,
/// of the sign-in that `file` keeps for `address`: the one kept, where it expires later than five
/// minutes ahead and the sign-in records no refresh; otherwise one refreshed under the file's
/// lock, after the file is read again, so that a process that waited for another uses the
/// successor the other kept, and after a recorded refresh is repeated. Each successor is written
/// before the access token it came with is used. The token of a companion resource, which the
/// sending of Yard Log alone asks for, is refreshed also once half of the lifetime it is kept with
/// has passed.
///
/// # Errors
///
/// The file holds no sign-in for `address`, or one only for a protected resource on another
/// origin or for a resource that reads as no address; the sign-in records a refresh in a member
/// that does not read, or does not cover `resource`; or a refresh is refused or cannot be made.
pub fn access_token(
    file: &Path,
    address: &str,
    resource: Option<&str>,
    timeout: Duration,
) -> Result<String, RemoteError> {
    let held = Kept::find(&entries(file), address)?;
    let wanted = held.wanted(address, resource)?;
    if let Some(token) = held.live(&wanted, oauth::now()) {
        return Ok(token);
    }
    let _lock = lock(file)?;
    let run = refresh::Run {
        file,
        address,
        timeout,
    };
    refresh::refreshed(&run, resource)
}

/// Why the kept sign-ins name no companion resource of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncovered {
    /// The file is there and does not read.
    Unreadable,
    /// The file holds no sign-in that `loft` could use for the address.
    NoSignIn,
    /// The sign-in covers no companion resource of the kind on the address's origin.
    NotListed,
}

/// The companion resource of `kind` that the sign-in `file` keeps for `address` covers. It takes
/// no lock, refreshes no token and makes no request.
///
/// # Errors
///
/// The file does not read, holds no sign-in for `address`, or one that covers no such resource.
pub fn companion(file: &Path, address: &str, kind: &str) -> Result<String, Uncovered> {
    let entries = readable(file).ok_or(Uncovered::Unreadable)?;
    let held = Kept::find(&entries, address).map_err(|_| Uncovered::NoSignIn)?;
    held.of_kind(address, kind).ok_or(Uncovered::NotListed)
}

/// A companion resource that a kept sign-in covers, as the sign-in names it, with the address of
/// the remote it is kept for and the client it was issued to. Each sign-in registers a client of
/// its own, so the client tells the very sign-in from the remote's next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Companion {
    pub remote: String,
    pub resource: String,
    pub client: String,
}

/// The companion resource of `kind` that each sign-in `file` keeps covers, where it covers one, in
/// the order of their remotes' addresses. As [`companion`], it only reads the file; one that does
/// not read holds none.
pub fn companions(file: &Path, kind: &str) -> Vec<Companion> {
    let entries = entries(file);
    let mut covered: Vec<Companion> = entries
        .keys()
        .filter_map(|remote| {
            let kept = Kept::find(&entries, remote).ok()?;
            let resource = kept.of_kind(remote, kind)?;
            Some(Companion {
                remote: remote.clone(),
                resource,
                client: kept.sign_in.client_id,
            })
        })
        .collect();
    covered.sort_unstable_by(|one, other| one.remote.cmp(&other.remote));
    covered
}

/// The access token for the remote's own protected resource of the sign-in that the person's
/// `loft/remotes.json` keeps for `address`, as [`access_token`] gives it: none where there is no
/// configuration directory to hold the file, so that a read finds no sign-in where a write still
/// refuses.
///
/// # Errors
///
/// As [`access_token`], and no sign-in where there is no configuration directory.
pub fn held(address: &str, timeout: Duration) -> Result<String, RemoteError> {
    let file = settings::path(FILE).ok_or_else(|| RemoteError::NoSignIn {
        address: address.to_owned(),
    })?;
    access_token(&file, address, None, timeout)
}

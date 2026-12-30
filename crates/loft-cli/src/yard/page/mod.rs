//! Where the branch's Yard Log is on the page. A command learns whether a page server runs from
//! `~/.yard/server.json`, which the running server writes, and from the lock the server holds
//! on `~/.yard/server.lock` for as long as its process runs: the operating system frees the
//! lock when the process ends, however it ends, so a file left by a server that stopped names
//! no running one. The command opens no connection: it adds its tree to `~/.yard/trees.json`,
//! which the page server reads, so that the address it gives names a tree the server serves.
//!
//! Beneath it lies what a command knows of the page server and what the page shows: the events
//! posted to the server, the trees and sessions it records in the machine's home, who may wait on
//! a submission, Yard Log's records rendered, the read's selection, the briefing an agent starts
//! with, and the `loft` views.

pub mod briefing;
pub mod post;
pub mod render;
pub mod render_assembly;
mod render_figures;
pub mod render_log;
pub mod render_qa;
mod render_runs;
pub mod render_spec_diff;
pub mod served;
pub mod sessions;
pub mod standing;
pub mod views;

use std::path::Path;
use std::sync::OnceLock;

use super::home_json::strings;
use serde_json::{Map, Value, json};

use crate::percent::encode;
use loft_ports::lock::{self, Locked};
use yardlog_store::YardStoreError;
use yardlog_store::home::{Home, HomeFile};

/// The lock a running page server holds, in `~/.yard/`.
pub const SERVER_LOCK: &str = "server.lock";

/// The port this process serves the page on, where it is the page server.
static SERVING: OnceLock<u16> = OnceLock::new();

/// Records that this process serves the page on `port`, so that what it answers names its own
/// address without looking for a page server.
pub fn serving(port: u16) {
    let _ = SERVING.set(port);
}

/// The page server `~/.yard/server.json` names, while it holds the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub port: u16,
    pub version: String,
    /// The process id the file gives, never used to tell whether the page server runs.
    pub pid: Option<u64>,
    pub instance: Option<String>,
    pub listen: Vec<String>,
}

/// The page server that runs, where one does: the lock on `~/.yard/server.lock` is held and
/// `~/.yard/server.json` names it with its port.
///
/// # Errors
///
/// The lock or the file cannot be read.
pub fn running(home: &Home) -> Result<Option<Running>, YardStoreError> {
    let held = home.dir().join(SERVER_LOCK);
    if !lock::is_held(&held)? {
        return Ok(None);
    }
    let Some(bytes) = home.read(HomeFile::Server)? else {
        return Ok(None);
    };
    let Ok(server) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(None);
    };
    let port = server["port"]
        .as_u64()
        .and_then(|port| u16::try_from(port).ok());
    let version = server["version"].as_str().map(ToOwned::to_owned);
    let pid = server["pid"].as_u64();
    let listen = strings(&server["listen"]);
    Ok(port.zip(version).map(|(port, version)| Running {
        port,
        version,
        pid,
        instance: server["instance"].as_str().map(str::to_owned),
        listen,
    }))
}

pub(in crate::yard) fn last_listen(home: &Home) -> Result<Vec<String>, YardStoreError> {
    let Some(bytes) = home.read(HomeFile::Server)? else {
        return Ok(Vec::new());
    };
    Ok(serde_json::from_slice::<Value>(&bytes)
        .map(|server| strings(&server["listen"]))
        .unwrap_or_default())
}

/// The page server's lock, taken where no process holds it, so that no page server starts while
/// the result lives; else the page server that holds it, or none where its holder has not given
/// its port in `~/.yard/server.json` yet, as a page server that is starting has not.
///
/// # Errors
///
/// The lock or the file cannot be read.
pub fn quiet(home: &Home) -> Result<Result<Locked, Option<Running>>, YardStoreError> {
    match lock::try_lock(&home.dir().join(SERVER_LOCK))? {
        Some(locked) => Ok(Ok(locked)),
        None => Ok(Err(running(home)?)),
    }
}

/// The address of `branch`'s Yard Log in `tree` on the page, or, where no page server runs, that
/// the page is unavailable, with the port it would listen on. Where a page server runs, `tree`
/// is first added to the trees it serves, so that the address names a tree it serves; a tree
/// that cannot be added leaves the page unavailable.
pub fn address(tree: &Path, branch: &str, port: u16) -> Value {
    let running = SERVING.get().copied().or_else(|| {
        let home = Home::from_env()?;
        let server = running(&home).ok().flatten()?;
        served::add(&home, tree).ok()?;
        Some(server.port)
    });
    match running {
        Some(port) => json!({
            "available": true,
            "port": port,
            "url": url(port, tree, branch),
        }),
        None => json!({ "available": false, "port": port }),
    }
}

/// The page's address for a branch's Yard Log in a tree.
pub fn url(port: u16, tree: &Path, branch: &str) -> String {
    format!(
        "http://127.0.0.1:{port}/#tree={}&branch={}",
        encode(&tree.display().to_string()),
        encode(branch)
    )
}

/// Inserts `value` under `name` where there is one, for the renderers of Yard Log's records,
/// which leave out a field a record does not have rather than give it as null.
fn put(fields: &mut Map<String, Value>, name: &str, value: Option<Value>) {
    if let Some(value) = value {
        fields.insert(name.to_owned(), value);
    }
}

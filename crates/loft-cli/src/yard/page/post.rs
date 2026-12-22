//! Posting to the page server that runs, as an adapter posts a session's events: with the control
//! token of `~/.yard/token` and no `Origin`, through the network client, which reaches the
//! loopback interface alone. A post that finds no token or no answer is lost, and says so.

use std::time::Duration;

use serde_json::Value;

pub use crate::machine::network::Delivery;
use yardlog_store::home::{Home, HomeFile};

/// Posts `body` to `path` of the page server on `port`; whether it accepted it.
pub fn post(home: &Home, port: u16, path: &str, body: &Value) -> bool {
    reply(home, port, path, body).is_some()
}

/// Posts `body` as [`post`] does, waiting up to `left` for the answer, and says what became of
/// the post; one made with no control token never reached the page server.
pub fn deliver(home: &Home, port: u16, path: &str, body: &Value, left: Duration) -> Delivery {
    let Some(server) = verified(home, port, left) else {
        return Delivery::Unreached;
    };
    server.post(path, body.to_string().as_bytes())
}

use crate::machine::yard_connection::LocalServer;
pub use crate::machine::yard_connection::ProbeFailure;

fn verified(home: &Home, port: u16, left: Duration) -> Option<LocalServer> {
    let running = super::running(home).ok()??;
    if running.port != port {
        return None;
    }
    probe(home, &running, left).ok()
}

pub fn probe(
    home: &Home,
    running: &super::Running,
    left: Duration,
) -> Result<LocalServer, ProbeFailure> {
    let token = home
        .read(HomeFile::Token)
        .ok()
        .flatten()
        .ok_or(ProbeFailure::TokenUnavailable)?;
    let connection = LocalServer::verify(
        running.port,
        &running.version,
        running.instance.as_deref().ok_or(ProbeFailure::Unknown)?,
        std::str::from_utf8(&token)
            .map_err(|_| ProbeFailure::TokenUnavailable)?
            .trim(),
        left,
    )?;
    (super::running(home).ok().flatten().as_ref() == Some(running))
        .then_some(connection)
        .ok_or(ProbeFailure::Unknown)
}

pub fn healthy(home: &Home, server: &super::Running, left: Duration) -> bool {
    probe(home, server, left).is_ok()
}

pub fn reply(home: &Home, port: u16, path: &str, body: &Value) -> Option<Vec<u8>> {
    match deliver(home, port, path, body, Duration::from_secs(1)) {
        Delivery::Answered(200, bytes) => Some(bytes),
        _ => None,
    }
}

/// Posts `body`, one event or a batch of them, to the page server `~/.yard/server.json` names
/// while it runs; whether it accepted them. With no page server running, nothing is posted.
pub fn events(home: &Home, body: &Value) -> bool {
    match super::running(home) {
        Ok(Some(running)) => post(home, running.port, "/api/events", body),
        _ => false,
    }
}

/// Posts `body` as [`events`] does, where the machine's Yard home is known; an event no page
/// server takes is dropped.
pub fn to_running(body: &Value) {
    if let Some(home) = Home::from_env() {
        let _ = events(&home, body);
    }
}

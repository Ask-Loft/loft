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
    let Ok(Some(token)) = home.read(HomeFile::Token) else {
        return Delivery::Unreached;
    };
    let token = String::from_utf8_lossy(&token);
    let body = body.to_string();
    crate::machine::network::deliver_local_json(port, path, token.trim(), body.as_bytes(), left)
}

/// The body of the page server's answer to `body`, where it accepted it.
fn reply(home: &Home, port: u16, path: &str, body: &Value) -> Option<Vec<u8>> {
    let Ok(Some(token)) = home.read(HomeFile::Token) else {
        return None;
    };
    let token = String::from_utf8_lossy(&token);
    let body = body.to_string();
    crate::machine::network::post_local_json(port, path, token.trim(), body.as_bytes())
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

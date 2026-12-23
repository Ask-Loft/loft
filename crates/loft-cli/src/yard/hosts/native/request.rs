//! What a host counted of its main agent's model requests, of one or of several together, as the session's
//! activity takes it in.

use serde_json::json;
use yardlog::Time;

use crate::yard::hosts::translator::{Counters, Group};
use crate::yard::session::digest::json_hex;

/// The most a count can be: the page counts in numbers that hold no more exactly.
pub const MOST: u64 = (1 << 53) - 1;

/// A model request of the main agent, or a group of them that its host counts together.
pub struct Request {
    /// The id of its event ([`request_id`]), by which the page server keeps it once however often it is told of.
    pub id: String,
    /// When it was made: as it is taken in, where the host doesn't say.
    pub at: Option<Time>,
    /// The model that answered, where the host names one.
    pub model: Option<String>,
    pub counters: Counters,
    /// What the host says of the group, where it is one.
    pub group: Option<Group>,
}

/// The id of the event that tells of the request a host's runtime calls `id` in `session`: the same however
/// often the request is told of, and one from which `id` cannot be read.
pub fn request_id(host: &str, session: &str, id: &str) -> String {
    format!("{host}-request-{}", json_hex(&json!([session, id])))
}

/// The counters of requests by what a host `counted`: its `input` whole, what of that was read from the
/// cache and written to it, and its output. The input that is told of is what no cache held, which only
/// all three tell. None where more of the input was cached than there was.
pub fn counters(counted: Counters) -> Option<Counters> {
    let (read, write) = (counted.cache_read, counted.cache_write);
    let fresh = match counted.input {
        Some(input) => Some(input.checked_sub(read.unwrap_or(0) + write.unwrap_or(0))?),
        None => None,
    };
    Some(Counters {
        input: fresh.filter(|_| read.is_some() && write.is_some()),
        ..counted
    })
}

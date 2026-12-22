//! What an Assembly cost, as the page server counts its requests into the totals files and sums
//! them: where each request lay on the line, the provider and the host's version, the host's
//! other counts, a totals file of an older format carried into the current one, and the usage it
//! cannot count or counts apart.

mod formats;
mod others;
mod placed;
mod steps;
mod sums;
mod usage;

use std::fs;

use serde_json::{Value, json};

use crate::common::served::Served;
use crate::common::yard::events::{event, tokens};
use crate::common::yard::{Yard, block};

/// A page server serving `yard`'s tree.
pub fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

/// A request of session `s1`'s main agent at second `second` on `opus`, of one token of each
/// count, with `more` fields.
pub fn request(yard: &Yard, second: u32, more: &Value) -> Value {
    let mut fields = json!({ "model": "opus", "tokens": tokens(1, 1, 1, 1) });
    for (name, value) in more.as_object().unwrap() {
        fields[name] = value.clone();
    }
    event(yard, "request", second, &fields)
}

/// The branch `yard`'s tree is on, as a read names it.
pub fn branch(yard: &Yard) -> String {
    yard.read("s1", &[])["branch"].as_str().unwrap().to_owned()
}

/// Session `s1`'s totals file in the Yard Log of the branch `yard`'s tree is on, as text: its
/// live copy where there is one, else the copy in Yard Log's folder.
pub fn totals(yard: &Yard) -> String {
    let branch = branch(yard);
    fs::read_to_string(yard.live(&branch).join("tokens/s1.yaml"))
        .or_else(|_| fs::read_to_string(yard.folder(&branch).join("tokens/s1.yaml")))
        .unwrap()
}

/// The key of the block `id` as session `s1`'s read gives it.
pub fn key_of(yard: &Yard, id: &str) -> String {
    let read = yard.read("s1", &[]);
    block(&read, id)["key"].as_str().unwrap().to_owned()
}

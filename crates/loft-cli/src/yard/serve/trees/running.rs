//! What the list says of a Yard Log by when the sessions that wrote it were last heard: whether one
//! of them runs, when the work ended where none does (its close, its Assembly's pause or the last
//! its sessions were heard), and, of an Assembly at work, that an interruption paused it. An entry
//! is kept until its Yard Log changes, with those sessions and their last change, and read by them
//! again at each listing.

use serde_json::{Value, json};
use yardlog::Time;
use yardlog::actor::identity::session_key;
use yardlog::assembly::standing::{Standing, State, acted, sessions};
use yardlog::log::Root;

use crate::yard::page::sessions::{Heard, stopped};

/// The fields of an entry that only the page server reads.
const SESSIONS: &str = "sessions";
const ACTED: &str = "acted";

/// Keeps with the list's entry `fields` the sessions of the agents that wrote the Yard Log whose
/// root is `root`, and when an agent last wrote it.
pub fn keep(fields: &mut Value, root: &Root) {
    let keys: Vec<String> = (sessions(root).into_iter())
        .map(|agent| session_key(&agent.host, &agent.session))
        .collect();
    fields[SESSIONS] = json!(keys);
    fields[ACTED] = json!(acted(root).map(|at| at.to_string()));
}

/// The list's entry `fields` as it reads at `now`, with what [`keep`] kept taken out; an entry
/// that kept nothing, such as that of a Yard Log that could not be read, is left as it is.
pub fn read(fields: &mut Value, heard: &Heard, now: Time) {
    let Some(kept) = fields.as_object_mut() else {
        return;
    };
    let Some(sessions) = kept.remove(SESSIONS) else {
        return;
    };
    let acted = kept.remove(ACTED).as_ref().and_then(time);
    let heard: Vec<Option<Time>> = (sessions.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .map(|key| heard.of(key))
        .collect();
    if let Some(assembly) = fields.get_mut("assembly") {
        interrupt(assembly, &heard, acted, now);
    }
    // An agent that writes Yard Log is heard by that change.
    let last = heard.iter().flatten().copied().chain(acted).max();
    let is_running = !stopped(last, now) && is_under_way(fields);
    fields["running"] = json!(is_running);
    if is_running {
        return;
    }
    let ended = time(&fields["closedAt"]).or_else(|| time(&fields["assembly"]["since"]));
    if let Some(ended) = ended.or(last) {
        fields["lastAt"] = json!(ended.to_string());
    }
}

/// Whether the Yard Log of the entry `fields` is one an agent works on: it is not closed, and
/// the Assembly it holds, where it holds one, is at work or waits on the person.
fn is_under_way(fields: &Value) -> bool {
    let state = fields["assembly"]["state"].as_str();
    fields["closed"] != true
        && state.is_none_or(|state| {
            [State::AtWork, State::WaitsOnYou]
                .iter()
                .any(|each| each.as_str() == state)
        })
}

/// The Assembly of an entry paused by an interruption, since the last of its agents was heard or
/// changed it, where it is at work and all of them went unheard.
fn interrupt(assembly: &mut Value, heard: &[Option<Time>], acted: Option<Time>, now: Time) {
    if assembly["state"] != State::AtWork.as_str() {
        return;
    }
    if let Some(since) = Standing::interruption(heard, acted, now) {
        assembly["state"] = json!(State::Paused.as_str());
        assembly["pausedBy"] = json!("interruption");
        assembly["since"] = json!(since.to_string());
    }
}

/// The time `value` holds, where it holds one.
fn time(value: &Value) -> Option<Time> {
    value.as_str()?.parse().ok()
}

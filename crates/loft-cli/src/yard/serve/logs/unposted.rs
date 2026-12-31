//! The events that are not recorded of each session that worked on a Yard Log, as the page shows
//! them above its views: what the sums and the activity beside them leave out.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::actor::act::CLAUDE_CODE;
use yardlog::actor::identity::SessionKey;
use yardlog_store::home::Home;

use crate::yard::caller::Continuations;
use crate::yard::page::sessions::unposted::{Unposted, all};
use crate::yard::page::sessions::{Heard, stopped};

/// The events that are not recorded of each session that worked on the Yard Log `fields` holds, by
/// what the page server keeps of them, and whether the session has stopped, which leaves them lost.
/// A session worked on it that keeps an activity in it or owns a stage of it, or that continues one
/// that does; none where what is kept does not read.
pub fn of(home: &Home, fields: &Value) -> Vec<Value> {
    let kept = all(home).unwrap_or_default();
    if kept.is_empty() {
        return Vec::new();
    }
    let worked = worked_on(fields);
    let continuations = Continuations::read(Some(home)).ok();
    let (heard, now) = (Heard::read(home), crate::yard::now().ok());
    let is_its = |session: &SessionKey| {
        let earlier = continuations.as_ref().map_or_else(Vec::new, |each| {
            each.chain(session.host(), session.session())
        });
        worked.contains(session)
            || (earlier.iter()).any(|each| worked.contains(&SessionKey::new(session.host(), each)))
    };
    let shown = kept.into_iter().filter(|(session, _)| is_its(session));
    shown
        .map(|(session, unposted)| {
            let last = heard.of(&session.to_string());
            let is_stopped = now.is_none_or(|now| stopped(last, now));
            entry(&session, &unposted, is_stopped)
        })
        .collect()
}

/// The sessions whose activity `fields` holds, and those whose agents own its stages.
fn worked_on(fields: &Value) -> BTreeSet<SessionKey> {
    let listed = |name: &str| fields[name].as_array().into_iter().flatten();
    let owners = listed("stages").map(|stage| &stage["owner"]);
    let agents = listed("activity").chain(owners);
    let sessions = agents.filter_map(|agent| {
        let host = agent["host"].as_str().unwrap_or(CLAUDE_CODE);
        Some(SessionKey::new(host, agent["session"].as_str()?))
    });
    sessions.collect()
}

fn entry(session: &SessionKey, unposted: &Unposted, is_stopped: bool) -> Value {
    json!({
        "host": session.host(),
        "session": session.session(),
        "events": unposted.events,
        "requests": unposted.requests,
        "since": unposted.since.to_string(),
        "reason": unposted.reason,
        "stopped": is_stopped,
    })
}

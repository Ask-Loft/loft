//! The run as the events the page server records: a turn's start, each request, and the turn's
//! end, recorded through the page server that runs or, with none, as it records them under its
//! lock; and what the page server's answer says was kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use serde_json::{Value, json};
use yardlog::Time;
use yardlog_store::home::Home;

use super::document::Run;
use crate::yard::failure::{self, Failure};
use crate::yard::page;

/// How long a recorder waits for the lock that another process naming no page server holds.
const WAIT: Duration = Duration::from_secs(10);
/// How long it waits between two tries of the lock.
const STEP: Duration = Duration::from_millis(100);

/// The events of a run, with the event ids of its requests new to the session's event log.
pub struct Events {
    pub events: Vec<Value>,
    pub new: BTreeSet<String>,
}

/// The events of `run` in `tree`, in the order they happened: the turn's start, each request,
/// then the turn's end. A request that names no time takes the time an event of its id was
/// first recorded at, else `now`, so that recording the same document again counts it once.
pub fn events(home: &Home, run: &Run, tree: &Path, now: Time) -> Events {
    let key = yardlog::actor::identity::session_key(&run.host, &run.session);
    let logged = logged_times(home, &key);
    let base = json!({
        "session": run.session,
        "host": run.host,
        "dir": tree.display().to_string(),
    });
    let at = |time: Time| Value::String(time.to_string());
    let requests: Vec<(Value, Time)> = run
        .requests
        .iter()
        .map(|request| {
            let time = request
                .at
                .or_else(|| logged.get(&request.event_id).copied())
                .unwrap_or(now);
            let mut event = base.clone();
            event["at"] = at(time);
            event["kind"] = json!("request");
            event["model"] = json!(request.model);
            event["tokens"] = Value::Object(request.tokens.clone());
            event["eventId"] = json!(request.event_id);
            event["task"] = json!(run.task.as_str());
            (event, time)
        })
        .collect();
    let first = requests.iter().map(|(_, time)| *time).min().unwrap_or(now);
    let last = requests.iter().map(|(_, time)| *time).max().unwrap_or(now);
    let turn = |kind: &str, time: Time| {
        let mut event = base.clone();
        event["at"] = at(time);
        event["kind"] = json!(kind);
        // The turn's own id names its time, so that a later run of the same task is a turn of
        // its own and a repeat of this one counts once.
        event["eventId"] = json!(format!("{}:{kind}:{time}", run.task.as_str()));
        event
    };
    let new = run
        .requests
        .iter()
        .filter(|request| !logged.contains_key(&request.event_id))
        .map(|request| request.event_id.clone())
        .collect();
    let mut events = vec![turn("turn.start", run.started.unwrap_or(first))];
    events.extend(requests.into_iter().map(|(event, _)| event));
    events.push(turn("turn.end", run.ended.unwrap_or(last)));
    Events { events, new }
}

/// The time each event id of session `key`'s event log was first recorded at.
fn logged_times(home: &Home, key: &str) -> BTreeMap<String, Time> {
    let mut times = BTreeMap::new();
    let Ok(Some(bytes)) = home.read_events(key) else {
        return times;
    };
    for line in bytes.split(|byte| *byte == b'\n') {
        let Ok(line) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        let (Some(id), Some(at)) = (line["eventId"].as_str(), line["at"].as_str()) else {
            continue;
        };
        if let Ok(at) = at.parse() {
            times.entry(id.to_owned()).or_insert(at);
        }
    }
    times
}

/// Records `events`: posted to the page server that runs, else as it records them, under its
/// lock, so that no page server starts meanwhile. Gives whether they were `posted` or
/// `written`, and the page server's answer. A lock that a process naming no page server holds,
/// such as another recorder, is waited for.
pub fn record(home: &Home, events: &[Value]) -> Result<(&'static str, Value), Failure> {
    let clock = crate::yard::clock();
    let began = clock.elapsed();
    loop {
        match page::quiet(home)? {
            Ok(_locked) => return Ok(("written", super::super::record_held(home, events))),
            Err(Some(running)) => {
                let answer = page::post::answer(home, running.port, "/api/events", &json!(events));
                return answer.map(|answer| ("posted", answer)).ok_or_else(|| {
                    Failure::one("page-server", "the page server did not take the requests")
                });
            }
            Err(None) if clock.elapsed().saturating_sub(began) < WAIT => clock.wait(STEP),
            Err(None) => {
                return Err(Failure::one(
                    "page-server",
                    "the page server's lock is held by a process that names no page server, \
                     such as another `loft yard usage`, and was not freed within ten seconds",
                ));
            }
        }
    }
}

/// The errors of the events the page server's `answer` did not keep, each named by its event
/// id, followed by how many of the new requests were counted; none where it kept them all.
pub fn not_kept(answer: &Value, run: &Events) -> Vec<Value> {
    let rejected = answer["rejected"].as_array().cloned().unwrap_or_default();
    let skipped = answer["skipped"].as_u64().unwrap_or(0);
    if rejected.is_empty() && skipped == 0 && answer["recorded"].is_u64() {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let mut lost = 0;
    for entry in &rejected {
        let event = entry["index"]
            .as_u64()
            .and_then(|i| run.events.get(usize::try_from(i).ok()?));
        let id = event
            .and_then(|event| event["eventId"].as_str())
            .unwrap_or("?");
        if run.new.contains(id) {
            lost += 1;
        }
        let message = entry["message"].as_str().unwrap_or("rejected");
        errors.push(failure::error(
            "events",
            &format!("`{id}` was not kept: {message}"),
        ));
    }
    if skipped > 0 || !answer["recorded"].is_u64() {
        lost = run.new.len();
        let message = "the events were not kept: no open Yard Log of the tree took them";
        errors.push(failure::error("events", message));
    }
    let counted = run.new.len().saturating_sub(lost);
    errors.push(failure::error(
        "events",
        &format!("{counted} request(s) counted"),
    ));
    errors
}

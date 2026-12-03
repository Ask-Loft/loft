//! The run as the events the page server records: a turn's start, each request, and the turn's
//! end, recorded through the page server that runs or, with none, as it records them under its
//! lock; and what the page server's answer says it kept.

use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::document::Run;
use crate::yard::failure::{self, Failure};
use crate::yard::page;
use crate::yard::session::digest;

/// How long a recorder waits for the lock that a process naming no running page server holds.
const WAIT: Duration = Duration::from_secs(10);
/// How long it waits between two tries.
const STEP: Duration = Duration::from_millis(100);

/// The events of `run` in `tree`, in the order they happened: the turn's start, each request,
/// then the turn's end, the start and end where the document leaves them out at its first and
/// last request's time.
pub fn events(run: &Run, tree: &Path) -> Vec<Value> {
    let base = json!({
        "session": run.session,
        "host": run.host,
        "dir": tree.display().to_string(),
    });
    let first = run.requests.iter().map(|request| request.at).min();
    let last = run.requests.iter().map(|request| request.at).max();
    // The turn's ids name the run by its requests' ids, so that a repeat of this run counts
    // once and another run of the same task, at whatever time, is a turn of its own.
    let ids: Vec<&str> = run.requests.iter().map(|r| r.event_id.as_str()).collect();
    let name = &digest::json_hex(&json!(ids))[..16];
    let turn = |kind: &str, at: Option<yardlog::Time>| {
        let mut event = base.clone();
        event["at"] = json!(at.map(|at| at.to_string()));
        event["kind"] = json!(kind);
        event["eventId"] = json!(format!("{}:{kind}:{name}", run.task.as_str()));
        event
    };
    let mut events = vec![turn("turn.start", run.started.or(first))];
    events.extend(run.requests.iter().map(|request| {
        let mut event = base.clone();
        event["at"] = json!(request.at.to_string());
        event["kind"] = json!("request");
        event["model"] = json!(request.model);
        event["tokens"] = Value::Object(request.tokens.clone());
        event["eventId"] = json!(request.event_id);
        event["task"] = json!(run.task.as_str());
        event
    }));
    events.push(turn("turn.end", run.ended.or(last)));
    events
}

/// Records `events`: posted to the page server that runs, else as it records them, under its
/// lock, once `check` passes there, so that no page server starts and Yard Log is as checked.
/// Gives whether they were `posted` or `written`, and the page server's answer. A lock that a
/// process naming no running page server holds, such as another recorder or a server that is
/// starting, is waited for, as is one held where `~/.yard/server.json` names a server that no
/// longer answers.
pub fn record(
    home: &Home,
    events: &[Value],
    check: impl Fn() -> Result<(), Failure>,
) -> Result<(&'static str, Value), Failure> {
    let clock = crate::yard::clock();
    let began = clock.elapsed();
    loop {
        match page::quiet(home)? {
            Ok(_locked) => {
                check()?;
                return Ok(("written", super::super::record_held(home, events)));
            }
            Err(Some(running)) => {
                let body = json!(events);
                if let Some(answer) = page::post::answer(home, running.port, "/api/events", &body) {
                    return Ok(("posted", answer));
                }
            }
            Err(None) => {}
        }
        if clock.elapsed().saturating_sub(began) >= WAIT {
            return Err(Failure::one(
                "page-server",
                "the page server's lock is held, and no page server took the requests within \
                 ten seconds",
            ));
        }
        clock.wait(STEP);
    }
}

/// What the page server's `answer` to `events` kept: how many of the run's requests it counted,
/// none it had recorded before, and an error for each event it did not keep. An answer that does
/// not account for every event is an error of its own.
pub fn kept(answer: &Value, events: &[Value]) -> (usize, Vec<Value>) {
    let indices = |name: &str| -> Vec<usize> {
        let list = answer[name].as_array().into_iter().flatten();
        list.filter_map(|entry| entry["index"].as_u64().or_else(|| entry.as_u64()))
            .filter_map(|index| usize::try_from(index).ok())
            .collect()
    };
    let (rejected, repeated) = (indices("rejected"), indices("repeated"));
    let (recorded, skipped) = (answer["recorded"].as_u64(), answer["skipped"].as_u64());
    let accounted = recorded
        .zip(skipped)
        .map(|(r, s)| r + s + rejected.len() as u64);
    let is_request = |index: &usize| events.get(*index).is_some_and(|e| e["kind"] == "request");
    let mut errors: Vec<Value> = answer["rejected"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|entry| {
            let event = entry["index"]
                .as_u64()
                .and_then(|i| events.get(usize::try_from(i).ok()?));
            let id = event
                .and_then(|event| event["eventId"].as_str())
                .unwrap_or("?");
            let message = entry["message"].as_str().unwrap_or("rejected");
            failure::error("events", &format!("`{id}` was not kept: {message}"))
        })
        .collect();
    if accounted != Some(events.len() as u64) || !answer["rejected"].is_array() {
        let message = format!("the page server's answer does not account for the events: {answer}");
        errors.push(failure::error("events", &message));
        return (0, errors);
    }
    if skipped != Some(0) {
        // Every event of a run names one session and one tree, so a skip is of all of them.
        let message = "no event was kept: no open Yard Log of the tree took them";
        errors.push(failure::error("events", message));
        return (0, errors);
    }
    let counted = (0..events.len())
        .filter(is_request)
        .filter(|index| !rejected.contains(index) && !repeated.contains(index))
        .count();
    (counted, errors)
}

#[cfg(test)]
mod tests;

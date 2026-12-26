//! The run as the events the page server records: a turn's start, each request, and the turn's
//! end, recorded through the page server that runs or, with none, as it records them under its
//! lock; and what the page server's answer says it kept.

use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use serde_json::{Value, json};
use yardlog_store::home::Home;

use super::super::discovery::against_ours;
use super::RESTART;
use super::document::Run;
use crate::yard::failure::{self, Failure};
use crate::yard::page::post::{self, Delivery};
use crate::yard::page::{self, Running};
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

/// How long a post waits for the page server's answer, which reads the session's event log
/// where the session is not in its memory.
const ANSWER: Duration = Duration::from_secs(30);

/// Records `events`: posted to the page server that runs, else as it records them, under its
/// lock, so that no page server starts meanwhile. `check` passes first, with the page server
/// posted to once it answers, or with none under the lock. Gives whether they were `posted` or
/// `written`, and the page server's answer. A lock that a process naming no page server that answers holds,
/// such as another recorder, a server that is starting or one `~/.yard/server.json` names
/// though it stopped, is waited for. A post that may have reached the page server is never
/// made again, so that its answer, lost, is never read from a second one.
pub fn record(
    home: &Home,
    events: &[Value],
    check: impl Fn(Option<&Running>) -> Result<(), Failure>,
) -> Result<(&'static str, Value), Failure> {
    let clock = crate::yard::clock();
    let began = clock.elapsed();
    loop {
        match page::quiet(home)? {
            Ok(_locked) => {
                check(None)?;
                return Ok(("written", super::super::record_held(home, events)));
            }
            // A page server `~/.yard/server.json` names is checked only once it answers, so that
            // the file of one that stopped is waited out as a lock that names none.
            Err(Some(running)) if answers(home, &running) => {
                check(Some(&running))?;
                if let Some(answer) = posted(home, &running, events)? {
                    return Ok(("posted", answer));
                }
            }
            Err(_) => {}
        }
        if clock.elapsed().saturating_sub(began) >= WAIT {
            return Err(lock_timeout(home));
        }
        clock.wait_for_lock(&home.dir().join(page::SERVER_LOCK), STEP);
    }
}

fn lock_timeout(home: &Home) -> Failure {
    let message = "the page server's lock is held, and no page server took the requests within \
                   ten seconds";
    // The registration may have changed during the last probe. It can suggest
    // a remedy even when the server could not prove its identity.
    if page::running(home)
        .ok()
        .flatten()
        .is_some_and(|server| against_ours(&server.version).is_lt())
    {
        return Failure::one(
            "page-server",
            format!("{message}. If the older page server is still running, {RESTART}"),
        );
    }
    Failure::one("page-server", message)
}

/// Without a usable token, compare the public instance and version for refusal
/// only. A legacy registration has no instance ID, so another listener of that
/// same older version can still cause a false refusal.
fn answers(home: &Home, running: &Running) -> bool {
    if running.instance.is_some() {
        match post::probe(home, running, Duration::from_secs(1)) {
            Ok(_) => return true,
            Err(post::ProbeFailure::TokenUnavailable) => {}
            Err(_) => return false,
        }
    }
    against_ours(&running.version).is_lt()
        && crate::machine::yard_connection::LocalServer::reports(
            running.port,
            &running.version,
            running.instance.as_deref(),
        )
        && page::running(home).ok().flatten().as_ref() == Some(running)
}

/// The answer of the page server that runs to `events`; none where the post never reached it.
fn posted(home: &Home, running: &Running, events: &[Value]) -> Result<Option<Value>, Failure> {
    let failed = |message: String| Failure::one("page-server", message);
    match post::deliver(home, running.port, "/api/events", &json!(events), ANSWER) {
        Delivery::Unreached => Ok(None),
        Delivery::Unanswered(why) => Err(failed(format!(
            "the page server may have the requests, but gave no answer ({why}): run the \
             command again, which counts none of them twice"
        ))),
        Delivery::Answered(status, body) if (200..300).contains(&status) => {
            serde_json::from_slice(&body)
                .map(Some)
                .map_err(|_| failed("the page server's answer is no JSON".to_owned()))
        }
        Delivery::Answered(status, body) => Err(failed(format!(
            "the page server refused the requests with HTTP {status}: {}",
            String::from_utf8_lossy(&body)
        ))),
    }
}

/// What the page server kept of a run.
pub struct Kept {
    /// How many of the run's requests it counted, none it held before.
    pub counted: usize,
    /// An error for each request it did not keep.
    pub errors: Vec<Value>,
    /// What else it did not do: a turn it did not keep, a session file it did not write.
    pub warnings: Vec<String>,
    /// The stages its requests counted toward, by their keys, or none, each once in the order
    /// the requests came; empty where the answer names none.
    pub stages: Vec<Option<String>>,
}

/// What the page server's `answer` to `events` kept; or, for an answer that does not account
/// for every event or does not name those it held before, as a page server of an older `loft`
/// does not, the error that refuses it.
pub fn kept(answer: &Value, events: &[Value]) -> Result<Kept, Value> {
    let unusable = |problem: &str| {
        let message = format!(
            "the page server's answer {problem}: {RESTART} \
             and run the command again, which counts nothing twice"
        );
        failure::error("page-server", &message)
    };
    let listed = |name: &str| -> Option<Vec<(usize, String)>> {
        answer[name]
            .as_array()?
            .iter()
            .map(|entry| entry_of(entry, events.len()))
            .collect()
    };
    let (Some(rejected), Some(unwritten)) = (listed("rejected"), listed("unwritten")) else {
        return Err(unusable("does not account for every event"));
    };
    let Some(repeated) = listed("repeated") else {
        return Err(unusable("does not name the events it held before"));
    };
    let (recorded, skipped) = (answer["recorded"].as_u64(), answer["skipped"].as_u64());
    let accounted = recorded
        .zip(skipped)
        .map(|(r, s)| r + s + rejected.len() as u64);
    if accounted != Some(events.len() as u64) {
        return Err(unusable("does not account for every event"));
    }
    let id = |index: usize| events[index]["eventId"].as_str().unwrap_or("?").to_owned();
    let is_request = |index: usize| events[index]["kind"] == "request";
    let mut kept = Kept {
        counted: 0,
        errors: Vec::new(),
        warnings: Vec::new(),
        stages: Vec::new(),
    };
    for entry in answer["stages"].as_array().into_iter().flatten() {
        let index = entry_of(entry, events.len()).map(|(index, _)| index);
        let stage = entry["stage"].as_str().map(ToOwned::to_owned);
        if index.is_some_and(is_request) && !kept.stages.contains(&stage) {
            kept.stages.push(stage);
        }
    }
    for (index, message) in &rejected {
        let line = format!("`{}` was not kept: {message}", id(*index));
        if is_request(*index) {
            kept.errors.push(failure::error("events", &line));
        } else {
            kept.warnings.push(line);
        }
    }
    for (index, message) in &unwritten {
        let line = format!(
            "`{}` was kept, but a session file was not written: {message}",
            id(*index)
        );
        kept.warnings.push(line);
    }
    if skipped != Some(0) {
        // Every event of a run names one session and one tree, so a skip is of all of them.
        for index in (0..events.len()).filter(|index| is_request(*index)) {
            let line = format!(
                "`{}` was skipped: no open Yard Log of the tree took it",
                id(index)
            );
            kept.errors.push(failure::error("events", &line));
        }
        return Ok(kept);
    }
    let lost: Vec<usize> = rejected
        .iter()
        .chain(&repeated)
        .map(|(index, _)| *index)
        .collect();
    kept.counted = (0..events.len())
        .filter(|index| is_request(*index) && !lost.contains(index))
        .count();
    Ok(kept)
}

/// The stage the requests of the task `task` counted toward, as the result names it, from the
/// `stages` the page server named, by their keys, which `id_of` gives the ids of; and a warning
/// where that is not the stage `read`, the task's when the command read Yard Log.
pub fn counted_toward(
    read: &str,
    stages: &[Option<String>],
    id_of: impl Fn(&str) -> String,
    task: &str,
) -> (Value, Option<String>) {
    let named: Vec<Option<String>> = stages
        .iter()
        .map(|key| key.as_deref().map(&id_of))
        .collect();
    let Some(last) = named.last() else {
        return (json!(read), None);
    };
    if named.len() == 1 && last.as_deref() == Some(read) {
        return (json!(read), None);
    }
    let warning = match named.as_slice() {
        [Some(stage)] => format!(
            "the task `{task}` moved to stage `{stage}` before the page server counted its \
             requests, which count there, not toward `{read}`"
        ),
        [None] => format!(
            "the page server counted the requests of the task `{task}` toward no stage, not \
             toward `{read}`"
        ),
        several => {
            let listed: Vec<String> = several
                .iter()
                .map(|stage| {
                    stage
                        .as_ref()
                        .map_or("no stage".to_owned(), |s| format!("`{s}`"))
                })
                .collect();
            format!(
                "the requests of the task `{task}` counted toward {}, not toward `{read}` alone",
                listed.join(", ")
            )
        }
    };
    (json!(last), Some(warning))
}

/// An entry of a list of the answer: an index of an event, or an object that names one and why.
fn entry_of(entry: &Value, events: usize) -> Option<(usize, String)> {
    let index = entry["index"].as_u64().or_else(|| entry.as_u64())?;
    let index = usize::try_from(index)
        .ok()
        .filter(|index| *index < events)?;
    Some((
        index,
        entry["message"].as_str().unwrap_or_default().to_owned(),
    ))
}

#[cfg(test)]
mod tests;

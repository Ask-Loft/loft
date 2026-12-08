//! The document `loft yard usage` reads: the run's host, session and task, its start and end
//! where it names them, and its requests, each with its event id, model, time and counts. A
//! field it does not define is refused, so that a misspelled one is never read as absent.

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use yardlog::session::usage::COUNTERS;
use yardlog::{Handle, Time};

use crate::yard::failure;
use crate::yard::session::event;

/// The fields of the document, and of each of its requests.
const RUN_FIELDS: [&str; 6] = ["host", "session", "task", "started", "ended", "requests"];
const REQUEST_FIELDS: [&str; 4] = ["eventId", "model", "at", "tokens"];

/// An outside run, as the document names it.
pub struct Run {
    pub host: String,
    pub session: String,
    pub task: Handle,
    pub started: Option<Time>,
    pub ended: Option<Time>,
    pub requests: Vec<Request>,
}

/// One of the run's requests.
pub struct Request {
    pub event_id: String,
    pub model: String,
    pub at: Time,
    /// The counts the request names, each by one of the four names of [`COUNTERS`].
    pub tokens: Map<String, Value>,
}

/// The run `document` names, or the error that names the field it lacks or gives wrongly.
pub fn read(document: &Value) -> Result<Run, Value> {
    known(document, &RUN_FIELDS, "", "the document")?;
    let task = Handle::parse(&text(document, "task", "task")?)
        .map_err(|error| refusal("task", &error.to_string()))?;
    let requests = match document["requests"].as_array() {
        Some(requests) if !requests.is_empty() => requests,
        _ => return Err(refusal("requests", "is missing or empty")),
    };
    let requests = requests
        .iter()
        .enumerate()
        .map(|(index, request)| read_request(index, request))
        .collect::<Result<Vec<_>, _>>()?;
    let mut ids = BTreeSet::new();
    if let Some(index) = requests
        .iter()
        .position(|r| !ids.insert(r.event_id.as_str()))
    {
        let problem = format!(
            "repeats an earlier request's: the event id `{}` is given twice",
            requests[index].event_id
        );
        return Err(refusal(&format!("requests[{index}].eventId"), &problem));
    }
    let run = Run {
        host: text(document, "host", "host")?,
        session: text(document, "session", "session")?,
        task,
        started: bound(document, "started")?,
        ended: bound(document, "ended")?,
        requests,
    };
    in_span(&run)?;
    Ok(run)
}

fn read_request(index: usize, request: &Value) -> Result<Request, Value> {
    let field = |name: &str| format!("requests[{index}].{name}");
    known(request, &REQUEST_FIELDS, &field(""), "a request")?;
    let tokens = request["tokens"]
        .as_object()
        .ok_or_else(|| refusal(&field("tokens"), "is missing or not an object"))?;
    for (name, value) in tokens {
        let at = field(&format!("tokens.{name}"));
        if !COUNTERS.contains(&name.as_str()) {
            return Err(refusal(
                &at,
                "is no count: name input, cacheRead, cacheWrite or output",
            ));
        }
        // A count left out is unreported, and makes the totals' accounting partial; one given
        // must be a whole number of at least zero.
        if value.as_u64().is_none() {
            return Err(refusal(&at, "is not a whole number of at least zero"));
        }
    }
    if tokens.is_empty() {
        let problem = "names none of input, cacheRead, cacheWrite and output";
        return Err(refusal(&field("tokens"), problem));
    }
    let at = match &request["at"] {
        Value::Null => return Err(refusal(&field("at"), "is missing")),
        given => time(given, &field("at"))?,
    };
    Ok(Request {
        event_id: text(request, "eventId", &field("eventId"))?,
        model: text(request, "model", &field("model"))?,
        at,
        tokens: tokens.clone(),
    })
}

/// Refuses a field of `value` that `fields` does not list, naming it after `prefix` as no field
/// of `what`.
fn known(value: &Value, fields: &[&str], prefix: &str, what: &str) -> Result<(), Value> {
    let Some(given) = value.as_object() else {
        return Err(failure::error("input", &format!("{what} is not an object")));
    };
    match given.keys().find(|name| !fields.contains(&name.as_str())) {
        Some(name) => Err(refusal(
            &format!("{prefix}{name}"),
            &format!("is no field of {what}"),
        )),
        None => Ok(()),
    }
}

/// The run's start or end, none where the document leaves it out; a `null` is no time.
fn bound(document: &Value, field: &str) -> Result<Option<Time>, Value> {
    document
        .get(field)
        .map(|value| time(value, field))
        .transpose()
}

/// Refuses a run whose end comes before its start, or a request outside them.
fn in_span(run: &Run) -> Result<(), Value> {
    if let (Some(started), Some(ended)) = (run.started, run.ended)
        && ended < started
    {
        return Err(refusal("ended", "comes before `started`"));
    }
    for (index, request) in run.requests.iter().enumerate() {
        let at = format!("requests[{index}].at");
        if run.started.is_some_and(|started| request.at < started) {
            return Err(refusal(&at, "comes before the run's start"));
        }
        if run.ended.is_some_and(|ended| request.at > ended) {
            return Err(refusal(&at, "comes after the run's end"));
        }
    }
    Ok(())
}

/// The text `value` holds under `name`, which the error calls `field`.
fn text(value: &Value, name: &str, field: &str) -> Result<String, Value> {
    value[name]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| refusal(field, "is missing or not text"))
}

/// The time `value` gives, read as the page server reads an event's time.
fn time(value: &Value, field: &str) -> Result<Time, Value> {
    value
        .as_str()
        .and_then(event::time)
        .ok_or_else(|| refusal(field, "is no UTC time"))
}

fn refusal(field: &str, problem: &str) -> Value {
    failure::error("input", &format!("`{field}` {problem}"))
}

//! The document `loft yard usage` reads: the run's host, session and task, its start and end
//! where it names them, and its requests, each with its event id, model, time and counts.

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use yardlog::{Handle, Time};

use crate::yard::failure;

/// The four counts of a request, as a model request's event names them.
pub const COUNTS: [&str; 4] = ["input", "cacheRead", "cacheWrite", "output"];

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
    pub at: Option<Time>,
    /// The counts the request names, each by one of [`COUNTS`].
    pub tokens: Map<String, Value>,
}

/// The run `document` names, or the error that names the field it lacks or gives wrongly.
pub fn read(document: &Value) -> Result<Run, Value> {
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
    Ok(Run {
        host: text(document, "host", "host")?,
        session: text(document, "session", "session")?,
        task,
        started: time(&document["started"], "started")?,
        ended: time(&document["ended"], "ended")?,
        requests,
    })
}

fn read_request(index: usize, request: &Value) -> Result<Request, Value> {
    let field = |name: &str| format!("requests[{index}].{name}");
    let tokens = request["tokens"]
        .as_object()
        .ok_or_else(|| refusal(&field("tokens"), "is missing or not an object"))?;
    for (name, value) in tokens {
        let at = field(&format!("tokens.{name}"));
        if !COUNTS.contains(&name.as_str()) {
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
    Ok(Request {
        event_id: text(request, "eventId", &field("eventId"))?,
        model: text(request, "model", &field("model"))?,
        at: time(&request["at"], &field("at"))?,
        tokens: tokens.clone(),
    })
}

/// The text `value` holds under `name`, which the error calls `field`.
fn text(value: &Value, name: &str, field: &str) -> Result<String, Value> {
    value[name]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| refusal(field, "is missing or not text"))
}

/// The time `value` gives, none where it is absent.
fn time(value: &Value, field: &str) -> Result<Option<Time>, Value> {
    match value {
        Value::Null => Ok(None),
        Value::String(at) => at
            .parse()
            .map(Some)
            .map_err(|_| refusal(field, "is no UTC time")),
        _ => Err(refusal(field, "is no UTC time")),
    }
}

fn refusal(field: &str, problem: &str) -> Value {
    failure::error("input", &format!("`{field}` {problem}"))
}

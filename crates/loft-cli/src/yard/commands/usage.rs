//! `loft yard usage` (the Record an outside run's tokens Feature): the tokens of a run that no
//! Loft hook saw, such as a reviewer a script started, counted into its session's totals toward
//! the stage of the task it is recorded by. Each request becomes a model request's event that
//! names the task, so that the page server's own rule counts it toward the task's stage as the
//! main agent's of the run's session: posted to the page server while one runs, else recorded as
//! the page server records it, under its lock. Yard Log itself is read, never written.

use std::path::Path;

use serde_json::{Map, Value, json};
use yardlog::{Agent, Handle, Time, YardLog};
use yardlog_store::Held;
use yardlog_store::home::Home;

use crate::finish::Finished;
use crate::yard::args::UsageArgs;
use crate::yard::branch::{self, Branch};
use crate::yard::failure::{self, Failure};
use crate::yard::{input, now, page, serve};

const SCHEMA: &str = "loft-yard-usage/1";
const OUTCOME: &str = "recorded";

/// The four counts of a request, as a model request's event names them.
const COUNTS: [&str; 4] = ["input", "cacheRead", "cacheWrite", "output"];

/// An outside run, as the document names it.
struct Run {
    host: String,
    session: String,
    task: Handle,
    requests: Vec<Request>,
}

/// One of the run's requests.
struct Request {
    event_id: String,
    model: String,
    at: Option<Time>,
    tokens: Map<String, Value>,
}

pub fn run(root: &Path, args: &UsageArgs) -> Finished {
    let as_json = args.output.json();
    let done = attempt(root, args);
    failure::end(SCHEMA, as_json, done, |_, fields| {
        format!(
            "Recorded {} request(s) of session {} toward stage `{}` ({})",
            fields["counted"], fields["session"], fields["stage"], fields["recorded"]
        )
    })
}

fn attempt(dir: &Path, args: &UsageArgs) -> Result<(&'static str, Value), Failure> {
    let document = input::json(&args.input)?;
    let branch = Branch::locate(args.tree.as_deref().unwrap_or(dir), args.beyond.clone())?;
    let held = branch.store.read().map_err(|error| store_failure(&error))?;
    let run = read_run(&document).map_err(|error| branch.refused(&held, vec![error]))?;
    let stage = stage_of(&branch, &held, &run)?;
    let at = now()?;
    let events: Vec<Value> = run
        .requests
        .iter()
        .map(|request| event(&run, request, branch.tree(), at))
        .collect();
    let recorded = record(&events)?;
    let mut fields = branch.fields(branch::revision_of(&held));
    fields["session"] = json!(run.session);
    fields["host"] = json!(run.host);
    fields["task"] = json!(run.task.as_str());
    fields["stage"] = json!(stage);
    fields["counted"] = json!(events.len());
    fields["recorded"] = json!(recorded);
    Ok((OUTCOME, fields))
}

/// The run the document names, or the error that names the field it lacks or gives wrongly.
fn read_run(document: &Value) -> Result<Run, Value> {
    let text = |field: &str| {
        document[field]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| refusal(field, "is missing or not text"))
    };
    let task =
        Handle::parse(&text("task")?).map_err(|error| refusal("task", &error.to_string()))?;
    let requests = match document["requests"].as_array() {
        Some(requests) if !requests.is_empty() => requests,
        _ => return Err(refusal("requests", "is missing or empty")),
    };
    let requests = requests
        .iter()
        .enumerate()
        .map(|(index, request)| read_request(index, request))
        .collect::<Result<_, _>>()?;
    Ok(Run {
        host: text("host")?,
        session: text("session")?,
        task,
        requests,
    })
}

fn read_request(index: usize, request: &Value) -> Result<Request, Value> {
    let field = |name: &str| format!("requests[{index}].{name}");
    let text = |name: &str| {
        request[name]
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| refusal(&field(name), "is missing or not text"))
    };
    let at = match &request["at"] {
        Value::Null => None,
        Value::String(at) => Some(
            at.parse()
                .map_err(|_| refusal(&field("at"), "is no UTC time"))?,
        ),
        _ => return Err(refusal(&field("at"), "is no UTC time")),
    };
    let tokens = request["tokens"]
        .as_object()
        .ok_or_else(|| refusal(&field("tokens"), "is missing or not an object"))?;
    for count in COUNTS {
        // A count left out is unreported, and makes the totals' accounting partial; one given
        // must be a whole number of at least zero.
        if tokens
            .get(count)
            .is_some_and(|value| value.as_u64().is_none())
        {
            let name = field(&format!("tokens.{count}"));
            return Err(refusal(&name, "is not a whole number of at least zero"));
        }
    }
    Ok(Request {
        event_id: text("eventId")?,
        model: text("model")?,
        at,
        tokens: COUNTS
            .iter()
            .filter_map(|count| Some(((*count).to_owned(), tokens.get(*count)?.clone())))
            .collect(),
    })
}

fn refusal(field: &str, problem: &str) -> Value {
    failure::error("input", &format!("`{field}` {problem}"))
}

/// The id of the stage the run's requests count toward: that of its task, which Yard Log must
/// hold, open, assigned to the run's session.
fn stage_of(branch: &Branch, held: &Held, run: &Run) -> Result<String, Failure> {
    let log = match held {
        Held::Log(log) => log,
        Held::Absent | Held::Newer(_) => return Err(branch.refused(held, vec![branch::absent()])),
    };
    let refused =
        |kind: &str, message: String| branch.refused(held, vec![failure::error(kind, &message)]);
    if log.is_closed() {
        return Err(refused(
            "closed",
            "Yard Log is closed, and counts no request".to_owned(),
        ));
    }
    let task = run.task.as_str();
    if log.find(&run.task).is_none() {
        return Err(refused("task", format!("Yard Log holds no task `{task}`")));
    }
    let agent = Agent::main_in(&run.host, &run.session);
    let Some(stage) = yardlog::stages::own_stage(log, &agent, Some(task)) else {
        return Err(refused(
            "task",
            format!(
                "the task `{task}` is not assigned to the session {} of {}",
                run.session, run.host
            ),
        ));
    };
    Ok(stage_id(log, &stage.to_string()))
}

/// A stage's id, by its key.
fn stage_id(log: &YardLog, key: &str) -> String {
    log.blocks()
        .find(|block| block.key.to_string() == key)
        .map_or_else(|| key.to_owned(), |block| block.id.as_str().to_owned())
}

/// A request as a model request's event of the run's session's main agent, in `tree`.
fn event(run: &Run, request: &Request, tree: &Path, now: Time) -> Value {
    json!({
        "session": run.session,
        "host": run.host,
        "dir": tree.display().to_string(),
        "at": request.at.unwrap_or(now).to_string(),
        "kind": "request",
        "model": request.model,
        "tokens": request.tokens,
        "eventId": request.event_id,
        "task": run.task.as_str(),
    })
}

/// Records `events`: posted to the page server that runs, else as it records them, under its
/// lock, so that no page server starts meanwhile; whether they were `posted` or `written`.
fn record(events: &[Value]) -> Result<&'static str, Failure> {
    let home = Home::from_env().ok_or_else(Failure::no_home)?;
    match page::quiet(&home).map_err(|error| store_failure(&error))? {
        Err(Some(running)) => {
            if page::post::post(&home, running.port, "/api/events", &json!(events)) {
                Ok("posted")
            } else {
                Err(Failure::one(
                    "page-server",
                    "the page server did not take the requests",
                ))
            }
        }
        Err(None) => Err(Failure::one(
            "page-server",
            "a page server is starting: run the command again once it serves",
        )),
        Ok(_locked) => {
            let answer = serve::record_held(&home, events);
            let rejected = answer["rejected"].as_array().map_or(0, Vec::len);
            if rejected > 0 || answer["skipped"].as_u64().unwrap_or(0) > 0 {
                return Err(Failure::one(
                    "events",
                    format!("the requests were not all recorded: {answer}"),
                ));
            }
            Ok("written")
        }
    }
}

fn store_failure(error: &yardlog_store::YardStoreError) -> Failure {
    Failure::one("store", error.to_string())
}

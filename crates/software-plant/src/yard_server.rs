//! The Yard Server simulator: an HTTP endpoint on the loopback interface that takes batches of
//! versions as Yard Server does. A test points the binary under test at it with
//! `LOFT_YARD_SERVER_ENDPOINT` and `LOFT_YARD_SERVER_TOKEN`, scripts how it answers, and reads the
//! requests it received and the records it stored. It holds each version once, by its key, in
//! memory, in the order it first received them, and answers each version of a batch with its
//! outcome. The remote simulator puts the same server behind a companion resource, where the
//! access tokens it issued for that resource are admitted in place of [`TOKEN`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::http::problem::{CODES, problem, refusal};
use crate::http::{Answer, Request, Responder, Response, Server, refusing_url};

/// The path that takes a batch of versions, under the server's address.
pub const BATCHES: &str = "/batches";

/// The format a batch of versions names.
pub const FORMAT: &str = "yardlog-batch/1";

/// The format of the answer to a batch: each version's key and outcome.
pub const ANSWER_FORMAT: &str = "yardlog-answer/1";

/// The most records a batch may hold.
pub const MOST_RECORDS: usize = 16;

/// The largest body of a batch, in bytes: 1 MiB.
pub const MOST_BYTES: usize = 1024 * 1024;

/// The bearer token a simulator of its own admits.
pub const TOKEN: &str = "simulated-yard-server-token";

/// What the simulator does once a batch is stored, or in place of storing it.
#[derive(Clone, Debug)]
pub enum Behavior {
    /// As Yard Server's contract states.
    Accepting,
    /// Stores the batch and closes the connection before a byte of its answer.
    HangingUp,
    /// Stores the batch and answers once the delay has passed.
    Late(Duration),
    /// Answers every request with this status, as a problem document.
    Failing(u16),
    /// Answers every request with this status and `Retry-After`, as a problem document.
    ComeBack { status: u16, retry_after: String },
    /// Answers every batch it admits with this status and exactly this body, storing nothing.
    Answering { status: u16, body: String },
    /// Answers a batch that holds one of the versions named by `keys` with this status and
    /// exactly this body, or never where it names none, storing nothing of it, and takes every
    /// other batch as [`Behavior::Accepting`] does.
    Blocking {
        keys: Vec<String>,
        answer: Option<(u16, String)>,
    },
    /// Answers each version named here `refused` with the code beside it, storing none of them,
    /// and takes the others as [`Behavior::Accepting`] does.
    Refusing(Named),
    /// Answers each version named here `later` with the code beside it, storing none of them,
    /// and takes the others as [`Behavior::Accepting`] does.
    PuttingOff(Named),
    /// Refuses a body larger than this many bytes, and takes a smaller one as
    /// [`Behavior::Accepting`] does.
    Limiting(usize),
    /// Accepts each connection and never answers.
    Silent,
}

/// Versions by their keys, each with the code the simulator answers it with.
type Named = Vec<(String, String)>;

/// A running Yard Server simulator.
pub struct YardServer {
    server: Server,
    batches: Arc<Batches>,
}

impl YardServer {
    /// A server that takes batches as Yard Server's contract states, admitting [`TOKEN`].
    #[must_use]
    pub fn accepting() -> Self {
        Self::start(Behavior::Accepting)
    }

    /// A server that stores each batch it takes, then closes the connection unanswered, as a
    /// server whose answer is lost does.
    #[must_use]
    pub fn hanging_up() -> Self {
        Self::start(Behavior::HangingUp)
    }

    /// A server that stores each batch it takes and answers it only after `delay`.
    #[must_use]
    pub fn late(delay: Duration) -> Self {
        Self::start(Behavior::Late(delay))
    }

    /// A server that answers every request with `status`, as a problem document.
    #[must_use]
    pub fn failing(status: u16) -> Self {
        Self::start(Behavior::Failing(status))
    }

    /// A server that asks to come back later: it answers every request with `status`, `429`
    /// with the code `rate_limited` or `503` with `service_unavailable`, and `retry_after` as
    /// its `Retry-After`.
    #[must_use]
    pub fn coming_back(status: u16, retry_after: &str) -> Self {
        Self::start(Behavior::ComeBack {
            status,
            retry_after: retry_after.to_owned(),
        })
    }

    /// A server that answers each version named in `versions` `refused` with the code beside
    /// it, and stores and answers the others as an accepting one does.
    #[must_use]
    pub fn refusing_versions(versions: &[(&str, &str)]) -> Self {
        Self::start(Behavior::Refusing(named(versions)))
    }

    /// A server that answers each version named in `versions` `later` with the code beside it,
    /// stores none of them, and stores and answers the others as an accepting one does.
    #[must_use]
    pub fn putting_off(versions: &[(&str, &str)]) -> Self {
        Self::start(Behavior::PuttingOff(named(versions)))
    }

    /// A server that answers every batch it admits `200` with exactly `body`, and stores
    /// nothing: an answer that does not read, leaves a version out or names an unknown outcome.
    #[must_use]
    pub fn answering(body: &str) -> Self {
        Self::answering_with(200, body)
    }

    /// A server that answers every batch it admits with `status` and exactly `body`, and
    /// stores nothing, as a proxy on the way that answers in Yard Server's place does.
    #[must_use]
    pub fn answering_with(status: u16, body: &str) -> Self {
        Self::start(Behavior::Answering {
            status,
            body: body.to_owned(),
        })
    }

    /// A server that lets no batch through that holds a version whose key `keys` names, as
    /// something on the way that refuses one version does: it answers such a batch with the
    /// status and exactly the body of `answer`, or never where there is none, stores nothing of
    /// it, and stores and answers every other batch as an accepting server does.
    #[must_use]
    pub fn blocking(keys: &[String], answer: Option<(u16, &str)>) -> Self {
        Self::start(Behavior::Blocking {
            keys: keys.to_vec(),
            answer: answer.map(|(status, body)| (status, body.to_owned())),
        })
    }

    /// A server that refuses a body larger than `most_bytes` with `413` and the code
    /// `payload_too_large`, as something on the way with a smaller limit than Yard Server's
    /// does, and takes a smaller one as an accepting server does.
    #[must_use]
    pub fn limiting(most_bytes: usize) -> Self {
        Self::start(Behavior::Limiting(most_bytes))
    }

    /// A server that accepts each connection and never answers.
    #[must_use]
    pub fn silent() -> Self {
        Self::start(Behavior::Silent)
    }

    /// The address of a server that refuses every connection.
    #[must_use]
    pub fn refusing() -> String {
        refusing_url()
    }

    fn start(behavior: Behavior) -> Self {
        let batches = Arc::new(Batches::new(behavior));
        let server = Server::start(AtRoot(Arc::clone(&batches)));
        Self { server, batches }
    }

    /// The server's base address, for `LOFT_YARD_SERVER_ENDPOINT`.
    #[must_use]
    pub fn url(&self) -> String {
        self.server.url()
    }

    /// Every request received, answered or not, in the order received.
    #[must_use]
    pub fn requests(&self) -> Vec<Request> {
        self.server.requests()
    }

    /// The records the server holds, one for each version, in the order it first received them.
    #[must_use]
    pub fn records(&self) -> Vec<Value> {
        self.batches.records()
    }
}

/// A Yard Server simulator of its own: its batches at the root of its address, under [`TOKEN`].
struct AtRoot(Arc<Batches>);

impl Responder for AtRoot {
    fn answer(&mut self, request: &Request) -> Answer {
        let admitted = request.bearer() == Some(TOKEN);
        self.0.answer(request, &request.path, admitted)
    }
}

fn named(versions: &[(&str, &str)]) -> Named {
    versions
        .iter()
        .map(|(key, code)| ((*key).to_owned(), (*code).to_owned()))
        .collect()
}

/// What a Yard Server simulator holds and how it answers, wherever its address lies and whatever
/// tokens it admits: its owner gives both with each request.
pub(crate) struct Batches {
    behavior: Behavior,
    stored: Mutex<Vec<Value>>,
}

impl Batches {
    pub(crate) fn new(behavior: Behavior) -> Self {
        Self {
            behavior,
            stored: Mutex::new(Vec::new()),
        }
    }

    /// The records held, one for each version, in the order first received.
    pub(crate) fn records(&self) -> Vec<Value> {
        self.held().clone()
    }

    fn held(&self) -> MutexGuard<'_, Vec<Value>> {
        self.stored.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer to `request`, `path` being its path after the server's address and `admitted`
    /// whether the server admits the token it presents.
    pub(crate) fn answer(&self, request: &Request, path: &str, admitted: bool) -> Answer {
        match &self.behavior {
            Behavior::Silent => return Answer::Hold,
            Behavior::Failing(status) => return failure(*status).into(),
            Behavior::ComeBack {
                status,
                retry_after,
            } => {
                let mut response = failure(*status);
                response
                    .headers
                    .push(("Retry-After".to_owned(), retry_after.clone()));
                return response.into();
            }
            _ => {}
        }
        let most_bytes = match self.behavior {
            Behavior::Limiting(most_bytes) => most_bytes,
            _ => MOST_BYTES,
        };
        let records = match admit(request, path, admitted, most_bytes) {
            Ok(records) => records,
            Err(refusal) => return refusal.into(),
        };
        match &self.behavior {
            Behavior::Answering { status, body } => return exactly(*status, body),
            Behavior::Blocking { keys, answer } if holds_one(&records, keys) => {
                return answer
                    .as_ref()
                    .map_or(Answer::Hold, |(status, body)| exactly(*status, body));
            }
            _ => {}
        }
        let outcomes: Vec<Value> = records
            .into_iter()
            .map(|record| self.settle(record))
            .collect();
        let response = Response::json(
            200,
            &json!({ "format": ANSWER_FORMAT, "outcomes": outcomes }),
        );
        match self.behavior {
            Behavior::HangingUp => Answer::HangUp,
            Behavior::Late(after) => Answer::Late { response, after },
            _ => response.into(),
        }
    }

    /// The outcome of `record`'s version, storing the record where the version is new.
    fn settle(&self, record: Value) -> Value {
        let key = version_key(&record).unwrap_or_default().to_owned();
        let (word, versions) = match &self.behavior {
            Behavior::Refusing(versions) => ("refused", versions.as_slice()),
            Behavior::PuttingOff(versions) => ("later", versions.as_slice()),
            _ => ("", [].as_slice()),
        };
        if let Some((_, code)) = versions.iter().find(|(named, _)| *named == key) {
            return outcome(&key, word, Some(code));
        }
        match kind_of(&record) {
            Kind::Taken => {}
            Kind::Lacking => return outcome(&key, "refused", Some("invalid_record")),
            Kind::Unknown => return outcome(&key, "later", Some("unknown_record")),
        }
        let mut stored = self.held();
        match stored.iter().find(|held| version_key(held) == Some(&key)) {
            Some(held) if held["version"] == record["version"] => outcome(&key, "held", None),
            Some(_) => outcome(&key, "conflict", None),
            None => {
                stored.push(record);
                outcome(&key, "stored", None)
            }
        }
    }
}

/// One version's outcome, with its code where it has one.
fn outcome(key: &str, outcome: &str, code: Option<&str>) -> Value {
    let mut value = json!({ "version": key, "outcome": outcome });
    if let Some(code) = code {
        value["code"] = json!(code);
    }
    value
}

/// The records of `request`, a body of at most `most_bytes`, or the refusal it is answered with,
/// `path` and `admitted` being as [`Batches::answer`] takes them.
fn admit(
    request: &Request,
    path: &str,
    admitted: bool,
    most_bytes: usize,
) -> Result<Vec<Value>, Response> {
    if path != BATCHES {
        return Err(refusal("not_found"));
    }
    if request.method != "POST" {
        return Err(refusal("method_not_allowed"));
    }
    if !admitted {
        return Err(refusal("unauthenticated"));
    }
    let json = request
        .header("Content-Type")
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(problem(415, "unsupported_media_type", Map::new()));
    }
    if request.body.len() > most_bytes {
        return Err(refusal("payload_too_large"));
    }
    records(&request.body).ok_or_else(|| refusal("invalid_request"))
}

/// The records of a batch of versions, where `body` is one the server can take.
fn records(body: &[u8]) -> Option<Vec<Value>> {
    let batch: Map<String, Value> = serde_json::from_slice(body).ok()?;
    if batch.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return None;
    }
    let records = batch.get("records")?.as_array()?;
    let readable = (1..=MOST_RECORDS).contains(&records.len())
        && records.iter().all(|record| version_key(record).is_some());
    readable.then(|| records.clone())
}

/// What a record is: a version of a block, of a session file or of `git.yaml` that holds the
/// fields of its kind, one that lacks a field of its kind or holds one of another type, or one
/// whose `record`, or a session file's `kind`, names a kind the simulator does not know.
enum Kind {
    Taken,
    Lacking,
    Unknown,
}

fn kind_of(record: &Value) -> Kind {
    let text = |name: &str| record.get(name).is_some_and(Value::is_string);
    let version = record.get("version").filter(|version| version.is_object());
    let contents = version.is_some_and(|v| v.get("contents").is_some_and(Value::is_object));
    let of = record.get("record").and_then(Value::as_str);
    let whole = match of {
        Some("version") => {
            ["stage", "block", "kind", "id"].into_iter().all(text) && version.is_some()
        }
        Some("session") => ["session", "kind"].into_iter().all(text) && contents,
        Some("git" | "root") => contents,
        Some(_) => return Kind::Unknown,
        None => false,
    };
    let file = record.get("kind").and_then(Value::as_str);
    if !(whole && text("yardLog")) {
        Kind::Lacking
    } else if of == Some("session") && !matches!(file, Some("activity" | "tokens")) {
        Kind::Unknown
    } else {
        Kind::Taken
    }
}

/// Whether one of `records` is of a version whose key `keys` names.
fn holds_one(records: &[Value], keys: &[String]) -> bool {
    records
        .iter()
        .filter_map(version_key)
        .any(|key| keys.iter().any(|named| named == key))
}

/// An answer of `status` with exactly `body`.
fn exactly(status: u16, body: &str) -> Answer {
    let mut response = Response::json(status, &Value::Null);
    response.body = body.as_bytes().to_vec();
    response.into()
}

/// The key of a record's version.
fn version_key(record: &Value) -> Option<&str> {
    record.get("version")?.get("key")?.as_str()
}

/// The problem document of an error scenario at `status`: the code the remote's closed set gives
/// that status, else `internal_error` for a server error and `invalid_request` for another.
fn failure(status: u16) -> Response {
    let code = CODES.iter().find(|(_, known)| *known == status).map_or(
        if status >= 500 {
            "internal_error"
        } else {
            "invalid_request"
        },
        |(code, _)| code,
    );
    problem(status, code, Map::new())
}

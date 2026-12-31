//! What the page server answers, by method and path:
//!
//! - `GET /` and `GET /<file>`: the page's files.
//! - `GET /api/version`: the page server's version and formats, as `loft yard protocol` gives
//!   them.
//! - `GET /api/trees`: every tree served and its current branch's Yard Log, the count of each
//!   repository's inherited Yard Logs, and the open submissions.
//! - `GET /api/inherited?repository=&filter=&from=`: a page of a repository's inherited Yard Logs.
//! - `GET /api/log?tree=<dir>&branch=<name>[&base=<branch>]`: a branch's Yard Log.
//! - `GET /api/stream`: the stream of changes.
//! - `POST /api/answer`: the person's answers and decisions, `{ tree, branch, answers }`.
//! - `POST /api/comment`: the person's comment on a block that waits, `{ tree, branch, block,
//!   text }`.
//! - `POST /api/assembly/pause`, `/resume` and `/back`: the person's pause, resume and return
//!   of an Assembly, `{ tree, branch, reason }`, a return with `to`, the station it goes back to.
//! - `POST /api/register`: a tree to serve, `{ tree }`, answered with the top of its worktree by
//!   its real path and as the request spelled it, and the real path of each tree served.
//! - `POST /api/heard`: a session live, `{ session, host, unposted, ended }`, answered with the real
//!   path of each tree served; `unposted` tells of the session's events that are not recorded,
//!   `{ events, requests, since, reason }`, where it has any. Where `ended` is true, the session goes
//!   by that id no longer: it is not heard, and nothing is kept of its events.
//! - `POST /api/events`: one of the mod's events, or a list of them.
//!
//! Each `POST` changes something, so it is taken only from the page or with the control token.

use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use super::guard::{Access, admit};
use super::http::{self, Request, Response};
use super::listener::{Connection, Reached};
use super::logs::assembly::Asked;
use super::stream::stream;
use super::{Server, assets, logs, trees};
use crate::yard::commands::protocol;
use crate::yard::failure::Failure;
use crate::yard::page::{served, sessions};
use crate::yard::session::event::host_in;
use yardlog::actor::identity::is_session_id;

fn health(server: &Server, request: &Request, reached: Reached) -> Response {
    if !reached.local() {
        return Response::refused(403, "health", "health is local");
    }
    if crate::yard::page::running(&server.home)
        .ok()
        .flatten()
        .is_none_or(|record| {
            record.instance.as_ref() != Some(&server.instance)
                || record.port != server.port
                || record.version != crate::machine::version::VERSION
        })
    {
        return Response::refused(503, "health", "the registration changed");
    }
    let mut value = json!({"instance":server.instance,"version":crate::machine::version::VERSION});
    if let Some(challenge) = request.header("yard-challenge") {
        value["proof"] = json!(crate::machine::yard_connection::yard_proof(
            &server.token,
            &server.instance,
            challenge
        ));
    }
    Response::json(200, &value)
}

/// A local adapter can verify the listener before posting on this same connection.
pub fn handle(server: &Server, mut connection: Connection) {
    let reached = connection.reached();
    let request = match http::read(&mut connection) {
        Ok(Some(request)) => request,
        Ok(None) => return,
        Err(message) => {
            let _ = http::write(
                &mut connection,
                &Response::refused(400, "request", &message),
            );
            return;
        }
    };
    if request.method == "GET" && request.path == "/api/stream" {
        match admit(&request, Access::Read, reached, &server.token) {
            Ok(()) => {
                connection.wait_without_limit();
                server.busy.fetch_add(1, Ordering::SeqCst);
                stream(server, connection);
                server.busy.fetch_sub(1, Ordering::SeqCst);
            }
            Err(refused) => {
                let _ = http::write(&mut connection, &refused);
            }
        }
        return;
    }
    server.busy.fetch_add(1, Ordering::SeqCst);
    let response = if server.stopping.load(Ordering::SeqCst) {
        Response::refused(503, "stopping", "the page server is stopping")
    } else {
        respond(server, &request, reached)
    };
    if request.path == "/api/health"
        && request.method == "GET"
        && response.status == 200
        && request.header("yard-challenge").is_some()
    {
        if http::write_response(&mut connection, &response, "keep-alive").is_ok()
            && let Ok(Some(post)) = http::read(&mut connection)
            && post.method == "POST"
            && !server.stopping.load(Ordering::SeqCst)
        {
            let _ = http::write(&mut connection, &respond(server, &post, reached));
        }
    } else {
        let _ = http::write(&mut connection, &response);
    }
    server.busy.fetch_sub(1, Ordering::SeqCst);
}

fn respond(server: &Server, request: &Request, reached: Reached) -> Response {
    let access = if request.method == "POST" {
        Access::Change
    } else {
        Access::Read
    };
    if let Err(refused) = admit(request, access, reached, &server.token) {
        return refused;
    }
    let home = &server.home;
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/health") => health(server, request, reached),
        ("GET", "/api/version") => Response::json(200, &protocol::report()),
        ("GET", "/api/trees") => match trees::listing(home, server.port, &server.entries) {
            Ok(listing) => Response::json(200, &listing),
            Err(failure) => failed(failure),
        },
        ("GET", "/api/inherited") => {
            let from = request.param("from").and_then(|from| from.parse().ok());
            let found = trees::inherited(
                home,
                server.port,
                &server.entries,
                request.param("repository").unwrap_or_default(),
                request.param("filter").unwrap_or_default(),
                from.unwrap_or(0),
            );
            match found {
                Ok(page) => Response::json(200, &page),
                Err(failure) => failed(failure),
            }
        }
        ("GET", "/api/log") => logs::read(
            home,
            &server.sessions,
            (request.param("tree"), request.param("branch")),
            server.port,
        ),
        ("POST", "/api/answer") => logs::answer(home, &server.sessions, &request.body, server.port),
        ("POST", "/api/comment") => logs::comment::comment(home, &request.body, server.port),
        ("POST", "/api/assembly/pause") => assembly(server, Asked::Pause, &request.body),
        ("POST", "/api/assembly/resume") => assembly(server, Asked::Resume, &request.body),
        ("POST", "/api/assembly/back") => assembly(server, Asked::Back, &request.body),
        ("POST", "/api/register") => register(server, &request.body),
        ("POST", "/api/heard") => heard(server, &request.body),
        ("POST", "/api/events") => server.sessions.record(home, &request.body),
        ("GET", path) if !path.starts_with("/api/") => match assets::find(path) {
            Some(asset) => Response::file(
                asset.kind,
                asset.encoding,
                asset.body,
                asset.tag(),
                request.header("if-none-match"),
            ),
            None => Response::refused(404, "path", &format!("the page has no file {path}")),
        },
        (_, path) => Response::refused(
            404,
            "path",
            &format!("the page server answers no {} {path}", request.method),
        ),
    }
}

fn register(server: &Server, body: &[u8]) -> Response {
    let sent: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let Some(tree) = sent["tree"].as_str() else {
        return Response::refused(400, "tree", "the request names no tree");
    };
    match served::register(&server.home, std::path::Path::new(tree), None) {
        Ok(registered) => {
            server.changes.fetch_add(1, Ordering::SeqCst);
            let mut answer = json!({ "tree": registered.tree.display().to_string() });
            if let Some(spelled) = registered.spelled {
                answer["spelled"] = json!(spelled.display().to_string());
            }
            with_served(server, &mut answer);
            Response::json(200, &answer)
        }
        Err(failure) => failed(failure),
    }
}

/// Records what the page asked of an Assembly. Its Yard Log changed, which the watch carries to
/// every open page.
fn assembly(server: &Server, asked: Asked, body: &[u8]) -> Response {
    logs::assembly::act(&server.home, asked, body, server.port)
}

/// Records that the session a mod names is live, and what the mod tells of its events that are not
/// recorded: its beat, every 5 seconds. The session is heard where what it tells cannot be kept, as
/// the next beat tells it again. One that has `ended`, as the mod names an id its session no longer
/// goes by, is not heard, and nothing is kept of its events, whatever is told of them.
fn heard(server: &Server, body: &[u8]) -> Response {
    let sent: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let Some(session) = sent["session"]
        .as_str()
        .filter(|session| is_session_id(session))
    else {
        return Response::refused(400, "session", "the request names no session");
    };
    let host = match host_in(&sent) {
        Ok(host) => host,
        Err(message) => return Response::refused(400, "host", message),
    };
    let has_ended = match sent.get("ended") {
        None => false,
        Some(Value::Bool(ended)) => *ended,
        Some(_) => return Response::refused(400, "ended", "`ended` is neither true nor false"),
    };
    let key = yardlog::actor::identity::session_key(host, session);
    let answer = crate::yard::now().and_then(|at| {
        let keep = |told: &Value| sessions::unposted::note(&server.home, &key, told, at);
        if has_ended {
            keep(&Value::Null)?;
            return Ok(json!({ "session": session }));
        }
        sessions::heard(&server.home, &key, at, None)?;
        let _ = keep(&sent["unposted"]);
        Ok(json!({ "session": session, "heard": at.to_string() }))
    });
    match answer {
        Ok(mut answer) => {
            with_served(server, &mut answer);
            Response::json(200, &answer)
        }
        Err(failure) => failed(failure),
    }
}

/// Adds to `answer`, as `trees`, the real path of each tree the page server serves, as the mod
/// classes paths against them. What was done stands where they cannot be read: the answer then
/// names none, and the mod keeps the trees it last learned.
fn with_served(server: &Server, answer: &mut Value) {
    if let Ok(served) = served::trees(&server.home) {
        let shown: Vec<String> = served
            .iter()
            .map(|tree| tree.display().to_string())
            .collect();
        answer["trees"] = json!(shown);
    }
}

fn failed(failure: Failure) -> Response {
    Response::json(409, &json!({ "errors": trees::failure_value(failure) }))
}

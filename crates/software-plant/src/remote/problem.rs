//! The error answers that are the remote's own: the problem documents that name the paths at fault
//! or the head, an answer that is no problem document, and the error answers of the authorization
//! server, which OAuth 2.0 shapes as `error` and `error_description`.

use serde_json::{Map, Value, json};

use crate::http::Response;
use crate::http::problem::problem;

/// `invalid_request`, naming the paths at fault.
#[must_use]
pub fn invalid(paths: &[String], detail: Option<&str>) -> Response {
    let mut members = Map::new();
    members.insert("paths".to_owned(), json!(paths));
    if let Some(detail) = detail {
        members.insert("detail".to_owned(), json!(detail));
    }
    problem(400, "invalid_request", members)
}

/// `conflict`, naming the head as its publish sequence and state root.
#[must_use]
pub fn conflict(head: Value, detail: Option<&str>) -> Response {
    let mut members = Map::new();
    members.insert("head".to_owned(), head);
    if let Some(detail) = detail {
        members.insert("detail".to_owned(), json!(detail));
    }
    problem(409, "conflict", members)
}

/// An answer that is not a problem document, for a scenario that fails without a code.
#[must_use]
pub fn plain(status: u16) -> Response {
    Response {
        status,
        headers: vec![("Content-Type".to_owned(), "text/html".to_owned())],
        body: b"<html><body>The service is not available.</body></html>".to_vec(),
    }
}

/// An OAuth 2.0 error answer: `error` at 400, as the registration and token endpoints give it.
#[must_use]
pub fn oauth(error: &str) -> Response {
    Response::json(
        400,
        &json!({ "error": error, "error_description": format!("simulated {error}") }),
    )
}

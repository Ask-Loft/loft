//! A Yard Server that answers its first requests as a test scripts them, one after another, where
//! the simulator answers every request by one rule; one that blocks named entries, with the entries
//! put for it; and what a server received, by version.

use std::collections::VecDeque;

use serde_json::{Value, json};
use software_plant::YardServer;
use software_plant::http::{Answer, Request, Responder, Response, Server};

use super::outcomes::waiting;
use crate::common::yard::Yard;
use crate::yard::connected::mode::{readdress, version_keys};

/// A problem document of a filter on the way.
pub const FORBIDDEN: &str = r#"{"title":"Forbidden","code":"forbidden"}"#;

/// `count` entries for an address not known yet, oldest first.
pub fn entries_put(yard: &Yard, count: usize) -> Vec<String> {
    waiting(yard, "http://127.0.0.1:1", count)
}

/// A server that answers its first requests with `answers`, and the entries of `yard` for it.
pub fn scripted(yard: &Yard, answers: Vec<Answer>) -> Server {
    let server = answering(answers);
    readdress(yard, &server.url());
    server
}

/// `count` entries, oldest first, for a server that lets no batch through that holds one of those
/// at the places `blocked`, and answers such a batch with `answer`.
pub fn blocking(
    yard: &Yard,
    count: usize,
    blocked: std::ops::Range<usize>,
    answer: (u16, &str),
) -> (YardServer, Vec<String>) {
    let put = entries_put(yard, count);
    let server = YardServer::blocking(&put[blocked], Some(answer));
    readdress(yard, &server.url());
    (server, put)
}

/// The version keys each of `requests` carried, in its order.
pub fn sent(requests: &[Request]) -> Vec<Vec<String>> {
    requests.iter().map(keys).collect()
}

/// The version keys `request` carried.
fn keys(request: &Request) -> Vec<String> {
    let batch: Value = serde_json::from_slice(&request.body).unwrap();
    version_keys(batch["records"].as_array().unwrap())
}

struct Script(VecDeque<Answer>);

impl Responder for Script {
    fn answer(&mut self, request: &Request) -> Answer {
        self.0.pop_front().unwrap_or_else(|| storing(request))
    }
}

/// An answer to `request` that gives each of its versions `stored`.
pub fn storing(request: &Request) -> Answer {
    let keys = keys(request);
    let stored: Vec<(&str, &str)> = keys.iter().map(|key| (&**key, "stored")).collect();
    settling(&stored)
}

/// A server that answers its first requests with `answers`, in their order, and answers every
/// version of each later one `stored`.
pub fn answering(answers: Vec<Answer>) -> Server {
    Server::start(Script(answers.into()))
}

/// An answer that gives each version its outcome, `refused` and `later` with a code after it.
pub fn settling(versions: &[(&str, &str)]) -> Answer {
    let outcomes: Vec<Value> = versions
        .iter()
        .map(|(key, outcome)| match outcome.split_once(' ') {
            Some((outcome, code)) => json!({"version": key, "outcome": outcome, "code": code}),
            None => json!({"version": key, "outcome": outcome}),
        })
        .collect();
    let answer = json!({"format": "yardlog-answer/1", "outcomes": outcomes});
    Response::json(200, &answer).into()
}

/// A problem document of `status` with `code`.
pub fn problem(status: u16, code: &str) -> Answer {
    Response::json(status, &json!({"title": "Refused", "code": code})).into()
}

/// A `429` that asks to come back after 2 minutes.
pub fn coming_back() -> Answer {
    let mut response = Response::empty(429);
    let after = ("Retry-After".to_owned(), "120".to_owned());
    response.headers.push(after);
    response.into()
}

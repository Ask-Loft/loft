//! The 5 minutes of a run that pass between a batch that does not go, its probe and its parts, or
//! before each sign-in was asked for a token.

use std::cell::Cell;
use std::fs;
use std::time::Duration;

use serde_json::{Map, Value, json};
use software_plant::YardServer;

use super::super::addresses::Credential;
use super::super::limits::{Limits, MOST_TIME};
use super::super::sending::Flushed;
use super::{Fresh, Stepping, WAIT, drained, filled};
use crate::connect::remote::signins::Companion;

/// The key of the oldest entry of an outbox that [`filled`] fills.
const OLDEST: &str = "00000000-0000-7000-8000-000000000000";

/// A run over `count` entries, of which the oldest does not go, that has time for `requests` of
/// them: the requests the server received, and what the run did.
fn cut_short(count: usize, requests: u32) -> (usize, Flushed) {
    let body = r#"{"code":"forbidden"}"#;
    let server = YardServer::blocking(&[OLDEST.to_owned()], Some((403, body)));
    let (outbox, _fresh) = filled(&server.url(), count);
    // The run reads the clock at 0 to set its limit, then before each request.
    let clock = Stepping {
        step: MOST_TIME / (requests + 1) + Duration::from_secs(1),
        passed: Cell::new(Duration::ZERO),
    };
    let flushed = drained(&outbox, &clock);
    (server.requests().len(), flushed)
}

#[test]
fn once_the_5_minutes_have_passed_no_probe_is_sent_and_the_batch_that_did_not_go_fails_the_run() {
    let (requests, flushed) = cut_short(4, 1);
    assert_eq!(requests, 1);
    assert_eq!((flushed.outcome, flushed.remaining()), ("failed", 4));
    assert!(flushed.put_off.is_empty());
    assert!(flushed.failed[0].why.contains("403"), "{flushed:?}");
}

#[test]
fn a_run_whose_5_minutes_pass_between_the_parts_of_a_batch_ends_sent_with_the_rest_unmarked() {
    // The batch of 8, the probe, and the older half of the 7 left, which does not go.
    let (requests, flushed) = cut_short(8, 3);
    assert_eq!(requests, 3);
    assert_eq!((flushed.outcome, flushed.sent), ("sent", 1));
    assert_eq!(flushed.remaining(), 7);
    assert!(flushed.put_off.is_empty());
    assert!(flushed.failed.is_empty(), "{flushed:?}");
    // Two requests more: the oldest entry alone, marked, and the two beside it, settled.
    let (requests, flushed) = cut_short(8, 5);
    assert_eq!(requests, 5);
    assert_eq!((flushed.outcome, flushed.sent), ("sent", 3));
    assert_eq!((flushed.later(), flushed.remaining()), (1, 4));
}

#[test]
fn a_run_whose_5_minutes_pass_before_every_sign_in_was_asked_names_no_client_to_wait_for() {
    let fresh = Fresh::new("loft-sign-ins");
    fs::create_dir_all(&fresh.0).unwrap();
    let file = fresh.0.join("remotes.json");
    let at = |path: &str| format!("https://remote.example/{path}");
    // Neither sign-in lists the Yard Server any more, so each is refused with nobody asked.
    let kept: Map<String, Value> = ["one", "two"]
        .into_iter()
        .map(|name| {
            let sign_in = json!({
                "tokenEndpoint": at("token"), "resource": at("documents"), "clientId": name,
                "accessToken": "a", "expiresAt": "2026-01-01T00:00:00Z", "refreshToken": "r",
            });
            (at(name), sign_in)
        })
        .collect();
    fs::write(&file, json!({ "remotes": kept }).to_string()).unwrap();
    let covering = ["one", "two"].map(|name| Companion {
        remote: at(name),
        resource: at("yard"),
        client: name.to_owned(),
    });
    let credential = Credential::SignIns {
        file,
        covering: covering.into(),
    };
    let refused = |step| {
        let clock = Stepping {
            step,
            passed: Cell::new(Duration::ZERO),
        };
        let given = credential.token(&Limits::new(&clock, WAIT));
        given.unwrap_err().refused_clients
    };
    assert_eq!(refused(Duration::from_secs(1)), ["one", "two"]);
    assert_eq!(refused(MOST_TIME), Vec::<String>::new());
}

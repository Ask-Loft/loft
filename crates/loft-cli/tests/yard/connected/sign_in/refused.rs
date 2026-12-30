//! The wait for a new sign-in, which a run records in `~/.yard/flush.json` with the client of each
//! kept sign-in that was refused: by the authorization server, or its token by Yard Server. A
//! failure that passes by itself records none, and a later run that replaces the record ends it.

use std::fs;

use serde_json::{Value, json};
use software_plant::http::Response;
use software_plant::remote::{Remote, document_address};
use software_plant::yard_server::Behavior;

use super::unsigned::withdrawn;
use super::{before, covered, kept, lapse, waiting};
use crate::common::remote::signed_in::{granted_over, keep, real_now};
use crate::common::yard::Yard;
use crate::yard::connected::flush::scripted::answering;
use crate::yard::connected::mode::{come_back_after, flush, flush_json, flush_record};

/// The clients that the record of the last run for the Yard Server of `remote` names.
pub fn refused(yard: &Yard, remote: &Remote) -> Value {
    flush_record(yard, &remote.companion("yard"))["refusedClients"].clone()
}

/// A machine whose kept sign-in to `remote` was refused in the last run, with an entry waiting.
pub fn refused_once(remote: &Remote) -> Yard {
    let yard = Yard::new();
    covered(&yard, &[remote], 0);
    lapse(&yard, remote);
    waiting(&yard, remote, 1);
    fails(&yard, &[]);
    yard
}

/// Runs a flush of `yard` under `variables`, which fails.
fn fails(yard: &Yard, variables: &[(&'static str, String)]) {
    let (code, failed) = flush(yard, variables);
    assert_eq!(
        (code, &failed["outcome"]),
        (Some(1), &json!("failed")),
        "{failed}"
    );
}

/// Ends the pause that the last run for the Yard Server of `remote` left.
pub fn unpaused(yard: &Yard, remote: &Remote) {
    come_back_after(yard, &remote.companion("yard"), real_now() - 1);
}

/// A sign-in over the Yard Server of `remote` whose token has expired and whose refresh the remote
/// refuses.
pub fn lapsed(remote: &Remote) -> Value {
    let mut lapsed = granted_over(remote, &["yard"], 0);
    lapsed["refreshToken"] = json!("one-the-remote-revoked");
    lapsed
}

#[test]
fn a_refused_refresh_records_the_client_of_the_kept_sign_in() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let client = kept(&yard, &remote)["clientId"].clone();
    assert!(client.is_string(), "{client}");
    assert_eq!(refused(&yard, &remote), json!([client]));
}

#[test]
fn of_two_refused_sign_ins_over_one_yard_server_the_record_names_both_clients() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let [first, second] = ["a", "b"].map(|key| document_address(remote.origin(), key));
    let (one, other) = (lapsed(&remote), lapsed(&remote));
    assert_ne!(one["clientId"], other["clientId"]);
    keep(&yard.scratch, &json!({ first: one, second: other }));
    waiting(&yard, &remote, 1);
    fails(&yard, &[]);
    assert_eq!(
        refused(&yard, &remote),
        json!([one["clientId"], other["clientId"]])
    );
}

#[test]
fn where_one_of_two_sign_ins_was_not_answered_or_not_so_that_it_reads_no_wait_is_recorded() {
    let garbled = answering(vec![Response::json(200, &json!({})).into()]);
    // Nothing listens on the first port.
    for endpoint in ["http://127.0.0.1:1", &garbled.url()] {
        let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
        let [first, second] = ["a", "b"].map(|key| document_address(remote.origin(), key));
        let mut unanswered = granted_over(&remote, &["yard"], 0);
        unanswered["tokenEndpoint"] = json!(endpoint);
        let both = json!({ first: lapsed(&remote), second: unanswered });
        keep(&yard.scratch, &both);
        waiting(&yard, &remote, 1);
        fails(&yard, &[]);
        assert_eq!(refused(&yard, &remote), json!([]), "{endpoint}");
    }
    assert_eq!(garbled.requests().len(), 1);
}

#[test]
fn a_token_yard_server_refuses_records_the_client_of_the_sign_in_that_gave_it() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let sign_in = withdrawn(granted_over(&remote, &["yard"], 3600));
    keep(&yard.scratch, &json!({ remote.address(): sign_in }));
    waiting(&yard, &remote, 1);
    fails(&yard, &[]);
    assert_eq!(refused(&yard, &remote), json!([sign_in["clientId"]]));
}

#[test]
fn a_token_of_the_variable_that_yard_server_refuses_records_no_wait() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    let variables = [
        ("LOFT_YARD_SERVER_ENDPOINT", remote.companion("yard")),
        (
            "LOFT_YARD_SERVER_TOKEN",
            "one-yard-server-refuses".to_owned(),
        ),
    ];
    fails(&yard, &variables);
    let record = flush_record(&yard, &remote.companion("yard"));
    assert!(record["why"].as_str().unwrap().contains("401"), "{record}");
    assert_eq!(record["refusedClients"], json!([]));
}

#[test]
fn a_later_run_that_sends_and_one_that_fails_otherwise_end_the_wait() {
    for (behavior, outcome) in [
        (Behavior::Accepting, "sent"),
        (Behavior::Failing(503), "failed"),
    ] {
        let remote = before(behavior);
        let yard = refused_once(&remote);
        assert_eq!(refused(&yard, &remote).as_array().unwrap().len(), 1);
        covered(&yard, &[&remote], 3600);
        unpaused(&yard, &remote);
        assert_eq!(flush(&yard, &[]).1["outcome"], outcome);
        assert_eq!(refused(&yard, &remote), json!([]), "{outcome}");
    }
}

#[test]
fn a_run_that_keeps_away_leaves_the_wait_recorded() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let recorded = refused(&yard, &remote);
    come_back_after(&yard, &remote.companion("yard"), real_now() + 600);
    assert_eq!(flush(&yard, &[]).1["outcome"], "paused");
    assert_eq!(refused(&yard, &remote), recorded);
    assert_eq!(recorded.as_array().unwrap().len(), 1);
}

#[test]
fn the_record_of_a_refused_sign_in_holds_none_of_its_tokens() {
    let remote = before(Behavior::Accepting);
    let yard = refused_once(&remote);
    let sign_in = kept(&yard, &remote);
    let text = fs::read_to_string(flush_json(&yard)).unwrap();
    for token in [
        &sign_in["accessToken"],
        &sign_in["refreshToken"],
        &sign_in["resources"][0]["accessToken"],
    ] {
        assert!(!text.contains(token.as_str().unwrap()), "{text}");
    }
}

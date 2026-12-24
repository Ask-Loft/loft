//! A run that no kept sign-in gives a token, or whose token Yard Server refuses, whichever request
//! it answers so: the run ends there, every entry it has not settled stays in the outbox, the error
//! says what mends a sign-in, and the flush keeps away from the address as after a batch that did
//! not go.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use software_plant::remote::{Remote, RemoteScenario, document_address};
use software_plant::yard_server::Behavior;

use super::{
    batches, before, companion, covered, kept, lapse, set, sign_in, token_requests, waiting,
};
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{example_address, granted_over, keep, real_now};
use crate::common::yard::Yard;
use crate::yard::connected::flush::scripted::{entries_put, problem, scripted, settling};
use crate::yard::connected::mode::{
    STAGE_BATCH, come_back_after, connected, entries, flush, flush_record, keys, notes, outbox,
    seconds_of, version_keys, write,
};
use crate::yard::connected::status::{line, status};

/// A remote under `scenario` with a Yard Server that takes every version.
pub fn under(scenario: RemoteScenario) -> Remote {
    Remote::start(scenario.accompanied_by(companion(Behavior::Accepting)))
}

#[test]
fn a_sign_in_the_remote_no_longer_refreshes_loses_no_version_and_a_new_one_sends_them_all() {
    let remote = before(Behavior::Accepting);
    let yard = Yard::new();
    write(&yard, "[]", &[]);
    sign_in(&yard, &remote, &["yard"]);
    lapse(&yard, &remote);
    let yard = set(yard, "true");
    write(&yard, STAGE_BATCH, &[]);
    write(&yard, &notes(17), &[]);
    let put = keys(&yard);
    assert_eq!(put.len(), 18);
    assert_eq!(remote.requests().len(), 0, "a write asks nobody");

    let (code, failed) = flush(&yard, &[]);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    let error = &failed["errors"][0];
    assert_eq!(error["kind"], "sign-in");
    let message = error["message"].as_str().unwrap();
    for named in [remote.address().as_str(), "`loft remote login`"] {
        assert!(message.contains(named), "{named}: {message}");
    }
    assert!(!message.contains("LOFT_REMOTE_TOKEN"), "{message}");
    assert_eq!((token_requests(&remote), batches(&remote)), (1, 0));
    assert_eq!(keys(&yard), put);
    assert_eq!(
        (&failed["later"], &failed["remaining"]),
        (&json!(0), &json!(18))
    );
    assert!(!outbox(&yard).join("dead").exists());

    covered(&yard, &[&remote], 3600);
    come_back_after(&yard, &remote.companion("yard"), real_now() - 1);
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(18)));
    assert_eq!(version_keys(&remote.records("yard")), put);
    assert_eq!(entries(&yard).len(), 0);
}

#[test]
fn a_silent_authorization_server_is_waited_for_as_a_batch_is_and_asks_for_no_sign_in() {
    let remote = under(RemoteScenario::silent(KEY));
    let yard = Yard::new();
    covered(&yard, &[&remote], 0);
    waiting(&yard, &remote, 1);
    let started = Instant::now();
    let (code, failed) = flush(&yard, &[("LOFT_YARD_SERVER_TIMEOUT", "1".to_owned())]);
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(1), "{took:?}");
    assert!(took < Duration::from_secs(4), "{took:?}");
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(failed["errors"][0]["kind"], "sign-in");
    let message = failed["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("did not answer"), "{message}");
    assert!(!message.contains("login"), "{message}");
    assert_eq!((entries(&yard).len(), batches(&remote)), (1, 0));
}

#[test]
fn a_run_that_got_no_token_keeps_away_longer_after_each_as_after_a_batch_that_did_not_go() {
    let remote = under(RemoteScenario::failing(KEY, 503, None));
    let yard = Yard::new();
    covered(&yard, &[&remote], 0);
    waiting(&yard, &remote, 1);
    let endpoint = remote.companion("yard");
    for (failures, least, most) in [(1, 3, 5), (2, 5, 10)] {
        let started = real_now();
        let (_, failed) = flush(&yard, &[]);
        let ended = real_now();
        let record = flush_record(&yard, &endpoint);
        assert_eq!(record["failures"], failures);
        assert_eq!(record["outcome"], "failed");
        assert_eq!(record["why"], failed["errors"][0]["message"]);
        assert!(record["why"].as_str().unwrap().contains("503"), "{record}");
        assert_eq!(failed["notBefore"], record["notBefore"]);
        let until = seconds_of(&record["notBefore"]);
        assert!(
            (started + least..=ended + most).contains(&until),
            "{record}"
        );
        let asked = token_requests(&remote);
        assert_eq!(flush(&yard, &[]).1["outcome"], "paused");
        assert_eq!(token_requests(&remote), asked, "a paused run asks for none");
        come_back_after(&yard, &endpoint, real_now() - 1);
    }
    assert!(!fs::exists(outbox(&yard).join("dead")).unwrap());
}

/// `sign_in` with an access token for its Yard Server that no Yard Server takes, though it has not
/// expired.
pub fn withdrawn(mut sign_in: Value) -> Value {
    sign_in["resources"][0]["accessToken"] = json!("one-yard-server-refuses");
    sign_in
}

/// The message of the one error, of the kind `kind`, of a flush of `yard` under `variables`, which
/// fails.
fn failure(yard: &Yard, variables: &[(&'static str, String)], kind: &str) -> String {
    let (code, failed) = flush(yard, variables);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(failed["errors"].as_array().unwrap().len(), 1);
    assert_eq!(failed["errors"][0]["kind"], kind);
    failed["errors"][0]["message"].as_str().unwrap().to_owned()
}

/// Asserts that `message` names the status, the remote at `address` and what signs in to it again.
fn names_the_login(message: &str, address: &str) {
    for named in ["401", address, "`loft remote login`"] {
        assert!(message.contains(named), "{named}: {message}");
    }
}

/// Asserts that `message` names the status, and neither a sign-in nor what signs in.
fn names_no_sign_in(message: &str) {
    assert!(message.contains("401"), "{message}");
    for unsaid in ["login", "sign-in"] {
        assert!(!message.contains(unsaid), "{unsaid}: {message}");
    }
}

/// Asserts that the last run for `endpoint` failed, the first in a row to, and marked nothing.
fn failed_unmarked(yard: &Yard, endpoint: &str) {
    let record = flush_record(yard, endpoint);
    assert_eq!(
        (&record["outcome"], &record["failures"], &record["later"]),
        (&json!("failed"), &json!(1), &json!({})),
        "{record}"
    );
}

#[test]
fn a_sign_in_whose_token_yard_server_refuses_loses_no_version_and_is_named_with_its_login() {
    let remote = before(Behavior::Accepting);
    let yard = Yard::new();
    write(&yard, "[]", &[]);
    sign_in(&yard, &remote, &["yard"]);
    let yard = set(yard, "true");
    covered(&yard, &[&remote], 3600);
    write(&yard, STAGE_BATCH, &[]);
    write(&yard, &notes(1), &[]);
    let put = keys(&yard);
    assert_eq!(put.len(), 2);
    let refused = withdrawn(kept(&yard, &remote));
    keep(&yard.scratch, &json!({ remote.address(): refused }));

    let message = failure(&yard, &[], "sign-in");
    names_the_login(&message, &remote.address());
    assert_eq!((token_requests(&remote), batches(&remote)), (0, 1));
    assert_eq!(keys(&yard), put);
    let endpoint = remote.companion("yard");
    failed_unmarked(&yard, &endpoint);
    assert!(!outbox(&yard).join("dead").exists());
    let last = line(&status(&yard, &[]).0, "last attempt");
    assert!(last.contains(&format!(" failed: {message}; ")), "{last}");

    covered(&yard, &[&remote], 3600);
    come_back_after(&yard, &endpoint, real_now() - 1);
    let (code, sent) = flush(&yard, &[]);
    assert_eq!((code, &sent["sent"]), (Some(0), &json!(2)));
    assert_eq!(version_keys(&remote.records("yard")), put);
}

#[test]
fn of_two_sign_ins_over_one_yard_server_the_one_that_gave_the_refused_token_is_named() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    let [first, second] = ["a", "b"].map(|key| document_address(remote.origin(), key));
    let mut lapsed = granted_over(&remote, &["yard"], 0);
    lapsed["refreshToken"] = json!("one-the-remote-revoked");
    let refused = withdrawn(granted_over(&remote, &["yard"], 3600));
    keep(&yard.scratch, &json!({ &first: lapsed, &second: refused }));
    waiting(&yard, &remote, 1);
    let message = failure(&yard, &[], "sign-in");
    assert!(message.contains(&second), "{message}");
    assert!(!message.contains(&first), "{message}");
}

#[test]
fn a_401_that_is_not_yard_server_s_own_advises_no_sign_in() {
    let body = "<html>401 Authorization Required</html>".to_owned();
    let (yard, remote) = (
        Yard::new(),
        before(Behavior::Answering { status: 401, body }),
    );
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    let message = failure(&yard, &[], "yard-server");
    names_no_sign_in(&message);
}

/// Keeps a sign-in, and no other, that covers the Yard Server at `endpoint`, and gives the address
/// of its remote. The remote that granted it gave the tokens alone, and is asked nothing.
fn covering(yard: &Yard, endpoint: &str) -> String {
    let address = example_address(endpoint);
    let mut sign_in = granted_over(&before(Behavior::Accepting), &["yard"], 3600);
    sign_in["resource"] = json!(address);
    sign_in["resources"][0]["resource"] = json!(endpoint);
    keep(&yard.scratch, &json!({ &address: sign_in }));
    address
}

/// The message of a flush of 5 entries that finds its token refused once `answered` of its requests
/// are: the batch, which draws a `500`, and its probe, which goes. The token is the variable's
/// where `by_variables` says, else a kept sign-in's; the address of its remote comes with it.
fn refused_after(answered: usize, by_variables: bool) -> (String, String) {
    let yard = Yard::new();
    let put = entries_put(&yard, 5);
    let mut answers = vec![
        problem(500, "internal_error"),
        settling(&[(&put[4], "stored")]),
    ];
    answers.truncate(answered);
    // More refusals than a run could send requests.
    answers.extend((0..10).map(|_| problem(401, "unauthenticated")));
    let server = scripted(&yard, answers);
    let address = covering(&yard, &server.url());
    let message = if by_variables {
        failure(&yard, &connected(&server.url()), "yard-server")
    } else {
        failure(&yard, &[], "sign-in")
    };
    assert_eq!(server.requests().len(), answered + 1, "{message}");
    failed_unmarked(&yard, &server.url());
    let left = if answered == 2 { 4 } else { 5 };
    assert_eq!(keys(&yard), put[..left]);
    (message, address)
}

#[test]
fn a_sign_in_s_refused_token_ends_the_run_and_names_its_login_whichever_request_the_refusal_answers()
 {
    for answered in 0..3 {
        let (message, address) = refused_after(answered, false);
        names_the_login(&message, &address);
    }
}

#[test]
fn the_variable_s_refused_token_ends_the_run_and_names_no_sign_in_whichever_request_the_refusal_answers()
 {
    for answered in 0..3 {
        let (message, _) = refused_after(answered, true);
        names_no_sign_in(&message);
    }
}

//! A run that no kept sign-in gives a token, or that Yard Server refuses the token of one: no
//! version goes, every entry stays in the outbox, the error says what mends it, and the flush keeps
//! away from the address as after a batch that did not go.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use software_plant::remote::{Remote, RemoteScenario, document_address};
use software_plant::yard_server::Behavior;

use super::{
    batches, before, companion, covered, kept, lapse, set, sign_in, token_requests, waiting,
};
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{granted_over, keep, real_now};
use crate::common::yard::Yard;
use crate::yard::connected::mode::{
    STAGE_BATCH, come_back_after, connected, entries, flush, flush_record, keys, notes, outbox,
    seconds_of, version_keys, write,
};
use crate::yard::connected::status::{line, status};

/// A remote under `scenario` with a Yard Server that takes every version.
fn under(scenario: RemoteScenario) -> Remote {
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
fn withdrawn(mut sign_in: Value) -> Value {
    sign_in["resources"][0]["accessToken"] = json!("one-yard-server-refuses");
    sign_in
}

/// The message of the one error of a flush of `yard` under `variables`, which fails.
fn failure(yard: &Yard, variables: &[(&'static str, String)]) -> String {
    let (code, failed) = flush(yard, variables);
    assert_eq!((code, &failed["outcome"]), (Some(1), &json!("failed")));
    assert_eq!(failed["errors"].as_array().unwrap().len(), 1);
    assert_eq!(failed["errors"][0]["kind"], "yard-server");
    failed["errors"][0]["message"].as_str().unwrap().to_owned()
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

    let message = failure(&yard, &[]);
    let address = remote.address();
    for named in ["401", address.as_str(), "`loft remote login`"] {
        assert!(message.contains(named), "{named}: {message}");
    }
    assert_eq!((token_requests(&remote), batches(&remote)), (0, 2));
    assert_eq!(keys(&yard), put);
    let endpoint = remote.companion("yard");
    assert_eq!(flush_record(&yard, &endpoint)["later"], json!({}));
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
    let message = failure(&yard, &[]);
    assert!(message.contains(&second), "{message}");
    assert!(!message.contains(&first), "{message}");
}

#[test]
fn a_refused_token_of_the_variable_is_told_without_the_sign_in_that_covers_the_same_address() {
    let (yard, remote) = (Yard::new(), before(Behavior::Accepting));
    covered(&yard, &[&remote], 3600);
    waiting(&yard, &remote, 1);
    let mut variables = connected(&remote.companion("yard"));
    variables[1].1 = "not-the-token".to_owned();
    let message = failure(&yard, &variables);
    assert!(message.contains("401"), "{message}");
    for unsaid in ["login", "sign-in"] {
        assert!(!message.contains(unsaid), "{unsaid}: {message}");
    }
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
    let message = failure(&yard, &[]);
    assert!(message.contains("401"), "{message}");
    assert!(!message.contains("login"), "{message}");
}

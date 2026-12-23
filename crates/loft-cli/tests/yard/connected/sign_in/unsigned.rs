//! A run that no kept sign-in gives a token: it sends nothing, leaves every entry in the outbox,
//! says what mends it, and keeps away from the address as after a batch that did not go.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::json;
use software_plant::remote::{Companion, Remote, RemoteScenario};
use software_plant::yard_server::Behavior;

use super::{batches, before, covered, kept, set, sign_in, token_requests, waiting};
use crate::common::remote::oauth::KEY;
use crate::common::remote::signed_in::{keep, real_now};
use crate::common::yard::Yard;
use crate::yard::connected::mode::{
    STAGE_BATCH, come_back_after, entries, flush, flush_record, keys, notes, outbox, seconds_of,
    write,
};

/// A remote under `scenario` with a Yard Server that takes every version.
fn under(scenario: RemoteScenario) -> Remote {
    let yard = Companion::new("yard", &["yard"]).before_yard_server(Behavior::Accepting);
    Remote::start(scenario.accompanied_by(yard))
}

#[test]
fn a_sign_in_the_remote_no_longer_refreshes_loses_no_version_and_a_new_one_sends_them_all() {
    let remote = before(Behavior::Accepting);
    let yard = Yard::new();
    write(&yard, "[]", &[]);
    sign_in(&yard, &remote, &["yard"]);
    let mut lapsed = kept(&yard, &remote);
    lapsed["refreshToken"] = json!("one-the-remote-revoked");
    keep(&yard.scratch, &json!({ remote.address(): lapsed }));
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
    let received: Vec<String> = remote
        .records("yard")
        .iter()
        .map(|record| record["version"]["key"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(received, put);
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

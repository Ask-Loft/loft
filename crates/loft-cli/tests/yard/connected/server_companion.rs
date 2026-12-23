//! The Yard Server simulator behind a companion resource of the remote simulator, as a deployment
//! that serves both from one origin places it: it passes the contract suite of a Yard Server
//! simulator of its own under the access tokens issued for the resource, refuses every other
//! token, and behaves as its scenario names whatever the remote does.

use std::time::{Duration, Instant};

use serde_json::Value;
use software_plant::remote::{self, Companion, Remote, RemoteScenario};
use software_plant::yard_server::{self, BATCHES, Behavior};

use crate::common::remote::calls::call;
use crate::common::remote::oauth::{KEY, metadata, refresh};
use crate::common::yard::records::fresh;
use crate::yard::connected::server_contract::{Target, outcomes, refusal, required, scenarios};

/// A companion resource of the kind `yard` with a Yard Server simulator behind it.
fn yard(behavior: Behavior) -> Companion {
    Companion::new("yard", &["yard"]).before_yard_server(behavior)
}

/// A remote with the companion resource [`yard`] gives.
fn remote(behavior: Behavior) -> Remote {
    Remote::start(RemoteScenario::accepting(KEY).accompanied_by(yard(behavior)))
}

/// The companion resource of `remote`, asked with an access token of a new sign-in over it.
fn signed_in(remote: &Remote) -> Target {
    let resource = remote.companion("yard");
    let grant = remote.grant_over(&[&remote.resource(), &resource]);
    Target::at(&resource, &grant.access[&resource])
}

#[test]
fn a_yard_server_behind_a_companion_resource_answers_each_scenario_as_the_contract_requires() {
    let remote = remote(Behavior::Accepting);
    assert_eq!(scenarios(&signed_in(&remote)), required());
}

#[test]
fn a_test_reads_the_records_and_the_requests_of_a_yard_server_behind_a_companion_resource() {
    let remote = remote(Behavior::Accepting);
    assert_eq!(remote.records("yard"), Vec::<Value>::new());
    let batch = fresh(2);
    let answer = signed_in(&remote).post(&batch);
    assert_eq!(outcomes(&answer), ["stored", "stored"]);
    assert_eq!(&Value::from(remote.records("yard")), &batch["records"]);
    let requests = remote.requests();
    let [request] = requests.as_slice() else {
        panic!("one request: {requests:?}");
    };
    assert_eq!(request.path, format!("/yard{BATCHES}"));
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body, batch);
}

/// Requires a batch sent to the Yard Server simulator behind `remote` with `token` to be refused
/// `unauthenticated` and to store nothing; `whose` names the token in a failure.
fn refused(remote: &Remote, whose: &str, token: Option<&str>) {
    let url = format!("{}{BATCHES}", remote.companion("yard"));
    let answer = call("POST", &url, token, Some(&fresh(1)));
    let unauthenticated = (401, Some("unauthenticated".to_owned()));
    assert_eq!(refusal(&answer), unauthenticated, "{whose}");
    assert_eq!(remote.records("yard"), Vec::<Value>::new(), "{whose}");
}

#[test]
fn a_yard_server_behind_a_companion_resource_refuses_every_token_not_issued_for_it() {
    let notes = Companion::new("notes", &["notes"]);
    let scenario = RemoteScenario::accepting(KEY)
        .accompanied_by(yard(Behavior::Accepting))
        .accompanied_by(notes);
    let remote = Remote::start(scenario);
    let (own, notes) = (remote.resource(), remote.companion("notes"));
    let grant = remote.grant_over(&[&own, &remote.companion("yard"), &notes]);
    refused(&remote, "the document's", Some(&grant.access[&own]));
    refused(&remote, "another companion's", Some(&grant.access[&notes]));
    refused(&remote, "the scenario's fixed one", Some(remote::TOKEN));
    refused(
        &remote,
        "a Yard Server simulator's own",
        Some(yard_server::TOKEN),
    );
    refused(&remote, "none", None);
}

#[test]
fn a_yard_server_behind_a_companion_resource_refuses_a_token_once_it_expires() {
    let remote = remote(Behavior::Accepting);
    let resource = remote.companion("yard");
    let grant = remote.grant_over(&[&resource]);
    assert!(remote.admits_at(&resource, &grant.access_token));
    remote.advance(Duration::from_secs(grant.expires_in));
    refused(&remote, "an expired one", Some(&grant.access_token));
}

#[test]
fn a_yard_server_behind_a_companion_resource_refuses_the_token_of_a_revoked_sign_in() {
    let remote = remote(Behavior::Accepting);
    let (own, resource) = (remote.resource(), remote.companion("yard"));
    let grant = remote.grant_over(&[&own, &resource]);
    let token = &grant.access[&resource];
    assert!(remote.admits_at(&resource, token));
    // A rotated refresh token presented again for another resource revokes the sign-in.
    let (_, server) = metadata(&remote);
    for (named, status) in [(&own, 200), (&resource, 400)] {
        let answer = refresh(&server, &grant.client_id, named, &grant.refresh_token);
        assert_eq!(answer.status, status, "{answer:?}");
    }
    refused(&remote, "a revoked sign-in's", Some(token));
}

#[test]
fn of_two_remotes_the_yard_server_behind_one_can_be_down_while_the_other_takes_batches() {
    let down = Remote::start(
        RemoteScenario::accepting(KEY)
            .retry_after("7")
            .accompanied_by(yard(Behavior::Failing(503))),
    );
    let busy = remote(Behavior::ComeBack {
        status: 429,
        retry_after: "120".to_owned(),
    });
    let up = remote(Behavior::Accepting);
    let answer = signed_in(&down).post(&fresh(1));
    let unavailable = (503, Some("service_unavailable".to_owned()));
    assert_eq!(refusal(&answer), unavailable);
    // The remote's own `Retry-After` is not the Yard Server's.
    assert_eq!(answer.header("retry-after"), None);
    let answer = signed_in(&busy).post(&fresh(1));
    assert_eq!(answer.status, 429);
    assert_eq!(answer.header("retry-after"), Some("120"));
    assert_eq!(outcomes(&signed_in(&up).post(&fresh(1))), ["stored"]);
    assert_eq!(up.records("yard").len(), 1);
    assert_eq!(down.records("yard").len() + busy.records("yard").len(), 0);
}

#[test]
fn a_silent_or_late_yard_server_behind_a_companion_resource_holds_up_nothing_else() {
    let delay = Duration::from_secs(3);
    for behavior in [Behavior::Silent, Behavior::Late(delay)] {
        let remote = remote(behavior.clone());
        let resource = remote.companion("yard");
        let token = remote.grant_over(&[&resource]).access_token;
        let quiet: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_millis(300)))
            .build()
            .into();
        let started = Instant::now();
        let sent = quiet
            .post(format!("{resource}{BATCHES}"))
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {token}"))
            .send(fresh(1).to_string());
        let unanswered = matches!(sent, Err(ureq::Error::Timeout(_)));
        assert!(unanswered, "{behavior:?}: {sent:?}");
        // The state answers the test, and the remote its next request, while the batch waits.
        assert_eq!(remote.refreshes(), 0);
        metadata(&remote);
        assert!(started.elapsed() < delay, "{behavior:?}");
        let stored = usize::from(matches!(behavior, Behavior::Late(_)));
        assert_eq!(remote.records("yard").len(), stored, "{behavior:?}");
    }
}

#[test]
fn a_late_yard_server_behind_a_companion_resource_answers_after_its_delay() {
    let delay = Duration::from_millis(400);
    let remote = remote(Behavior::Late(delay));
    let started = Instant::now();
    let answer = signed_in(&remote).post(&fresh(1));
    assert!(started.elapsed() >= delay);
    assert_eq!(outcomes(&answer), ["stored"]);
}

#[test]
fn a_yard_server_behind_a_companion_resource_on_another_origin_lies_on_that_origin_alone() {
    let scenario =
        RemoteScenario::accepting(KEY).accompanied_by(yard(Behavior::Accepting).elsewhere());
    let remote = Remote::start(scenario);
    let target = signed_in(&remote);
    assert_eq!(outcomes(&target.post(&fresh(1))), ["stored"]);
    assert_eq!(remote.requests_elsewhere().len(), 1);
    let here = format!("{}/yard{BATCHES}", remote.origin());
    assert_eq!(call("POST", &here, None, Some(&fresh(1))).status, 404);
    assert_eq!(remote.records("yard").len(), 1);
}

#[test]
fn a_companion_resource_with_no_yard_server_behind_it_answers_not_found_under_its_address() {
    let scenario = RemoteScenario::accepting(KEY)
        .accompanied_by(yard(Behavior::Failing(503)))
        .accompanied_by(Companion::new("yards", &["yards"]));
    let remote = Remote::start(scenario);
    let resource = remote.companion("yards");
    let grant = remote.grant_over(&[&resource]);
    let answer = Target::at(&resource, &grant.access_token).post(&fresh(1));
    assert_eq!(refusal(&answer), (404, Some("not_found".to_owned())));
}

//! `loft publish` of a connected document, as the shared rules of reaching a remote hold it:
//! the address and token the environment names, the sign-in and its refresh, a kept sign-in for
//! a resource on another origin, the refusals and their waits, and the time limit, run under the
//! remote and git simulators.

use std::fs;

use serde_json::json;
use software_plant::BrowserScenario;
use software_plant::remote::wire::{pairs, value};
use software_plant::remote::{RemoteScenario, TOKEN};

use crate::common::remote::connected::{Connected, connected};
use crate::common::remote::signed_in;
use crate::common::remote::signed_in::{granted, keep, name_remote, sign_ins};
use crate::common::tree;

#[test]
fn the_environment_names_the_address_and_the_token_for_one_run() {
    let run = connected(1, 1, RemoteScenario::accepting);
    name_remote(
        &run.scratch,
        Some(&crate::common::remote::signed_in::example_address(
            "https://elsewhere.example",
        )),
        true,
    );
    // A sign-in kept for the address, about to expire, is neither used nor refreshed.
    keep(
        &run.scratch,
        &json!({ run.remote.address(): granted(&run.remote, 60) }),
    );
    let file = fs::read(signed_in::sign_ins_file(&run.scratch)).unwrap();
    run.change();
    let address = run.remote.address();
    let output = run.publish_with(&[
        ("LOFT_REMOTE_ENDPOINT", &address),
        ("LOFT_REMOTE_TOKEN", TOKEN),
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    for request in run.remote.requests() {
        assert_eq!(
            request.header("authorization"),
            Some(format!("Bearer {TOKEN}").as_str())
        );
    }
    assert_eq!(run.remote.refreshes(), 0);
    assert_eq!(
        fs::read(signed_in::sign_ins_file(&run.scratch)).unwrap(),
        file
    );
}

#[test]
fn without_a_sign_in_the_publish_is_refused_naming_the_address_and_login() {
    let run = connected(1, 1, RemoteScenario::accepting);
    // The file holds a sign-in, but for another address.
    keep(
        &run.scratch,
        &json!({ crate::common::remote::signed_in::example_address("https://other.example"): granted(&run.remote, 3600) }),
    );
    run.change();
    let output = run.publish();
    assert_eq!(output.status.code(), Some(1));
    let message = Connected::message(&output);
    for said in [
        run.remote.address().as_str(),
        "LOFT_REMOTE_TOKEN",
        "loft remote login",
        &run.history.key,
    ] {
        assert!(message.contains(said), "{said}: {message}");
    }
    assert!(run.remote.requests().is_empty(), "no connection is opened");
}

#[test]
fn publish_with_a_sign_in_kept_for_a_resource_on_another_origin_is_refused_naming_that_resource() {
    let run = connected(1, 1, RemoteScenario::accepting);
    run.change();
    let before = tree(&run.scratch.0);
    let resource = "http://127.0.0.1:9/documents";
    // With an hour left its token would be sent; with a minute left it would be refreshed first.
    for seconds in [3600, 60] {
        let mut kept = granted(&run.remote, seconds);
        kept["resource"] = json!(resource);
        keep(&run.scratch, &json!({ run.remote.address(): kept }));
        let output = run.publish();
        assert_eq!(output.status.code(), Some(1), "{seconds}: {output:?}");
        let error = &signed_in::document(&output)["errors"][0];
        // The kind of the error that a publish without a sign-in gives.
        assert_eq!(error["kind"], "refused", "{seconds}: {error}");
        let message = error["message"].as_str().unwrap_or_default();
        let address = run.remote.address();
        for said in [
            address.as_str(),
            resource,
            "another origin",
            "LOFT_REMOTE_TOKEN",
            "`loft remote set <address>` with an address on http://127.0.0.1:9 names the remote",
            "`loft remote login` signs in again once the remote serves its protected resource on the address's origin",
        ] {
            assert!(message.contains(said), "{seconds}: {said}: {message}");
        }
        assert!(!message.contains("no sign-in"), "{seconds}: {message}");
        assert!(
            run.remote.requests().is_empty(),
            "{seconds}: no connection is opened"
        );
        assert_eq!(
            sign_ins(&run.scratch)[address.as_str()],
            kept,
            "{seconds}: nothing is written"
        );
        assert_eq!(
            tree(&run.scratch.0),
            before,
            "{seconds}: no file of the tree is written"
        );
    }
}

#[test]
fn a_kept_sign_in_whose_resource_reads_as_no_address_is_no_sign_in() {
    let run = connected(1, 1, RemoteScenario::accepting);
    run.change();
    let before = tree(&run.scratch.0);
    let address = run.remote.address();
    // With an hour left its token would be sent; with a minute left it would be refreshed first.
    let cases = ["", "documents", "ftp://127.0.0.1/documents"]
        .into_iter()
        .flat_map(|resource| [(resource, 3600), (resource, 60)]);
    for (resource, seconds) in cases {
        let mut kept = granted(&run.remote, seconds);
        kept["resource"] = json!(resource);
        keep(&run.scratch, &json!({ address.as_str(): kept }));
        let output = run.publish();
        assert_eq!(output.status.code(), Some(1), "{resource:?}: {output:?}");
        let error = &signed_in::document(&output)["errors"][0];
        assert_eq!(error["kind"], "refused", "{resource:?}: {error}");
        let message = error["message"].as_str().unwrap_or_default();
        assert!(
            message.starts_with(&format!("no sign-in to {address}")),
            "{resource:?}: {message}"
        );
        assert!(
            !message.contains("another origin"),
            "{resource:?}: {message}"
        );
        assert!(
            run.remote.requests().is_empty(),
            "{resource:?} {seconds}: neither refreshed nor sent"
        );
        assert_eq!(
            sign_ins(&run.scratch)[address.as_str()],
            kept,
            "{resource:?} {seconds}: the kept sign-in is left as it was"
        );
        assert_eq!(
            tree(&run.scratch.0),
            before,
            "{resource:?} {seconds}: no file of the tree is written"
        );
    }
}

#[test]
fn an_expiring_sign_in_is_refreshed_first_and_a_lapsed_one_names_login() {
    for (lapsing, code) in [(false, 0), (true, 1)] {
        let run = connected(1, 1, |key| {
            let scenario = RemoteScenario::accepting(key);
            if lapsing {
                scenario.lapsing()
            } else {
                scenario
            }
        });
        let kept = granted(&run.remote, 60);
        keep(&run.scratch, &json!({ run.remote.address(): kept }));
        run.change();
        let (mut command, browser) =
            signed_in::command(&run.scratch, BrowserScenario::Visiting, Some(&run.git));
        let output = command
            .args(["publish", "--format", "json"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        assert_eq!(
            browser.visits(),
            Vec::<String>::new(),
            "no browser is opened"
        );
        let now = &sign_ins(&run.scratch)[run.remote.address()];
        if lapsing {
            let message = Connected::message(&output);
            assert!(
                message.contains("lapsed") && message.contains("loft remote login"),
                "{message}"
            );
            assert_eq!(*now, kept, "nothing is written");
        } else {
            assert_eq!(run.remote.refreshes(), 1);
            assert_ne!(now["refreshToken"], kept["refreshToken"]);
            let refresh = run
                .remote
                .requests()
                .into_iter()
                .find(|r| r.path == "/auth/token")
                .unwrap();
            assert_eq!(refresh.method, "POST");
            assert_eq!(
                refresh.header("content-type"),
                Some("application/x-www-form-urlencoded")
            );
            let form = pairs(&String::from_utf8_lossy(&refresh.body));
            for (field, kept) in [
                ("grant_type", json!("refresh_token")),
                ("refresh_token", kept["refreshToken"].clone()),
                ("client_id", kept["clientId"].clone()),
                ("resource", kept["resource"].clone()),
            ] {
                assert_eq!(value(&form, field), kept.as_str(), "{field}");
            }
            let publish = run.publish_requests().remove(0);
            assert_eq!(
                publish.header("authorization"),
                Some(format!("Bearer {}", now["accessToken"].as_str().unwrap()).as_str())
            );
        }
    }
}

#[test]
fn a_refusal_is_reported_with_its_status_and_code_and_says_when_to_try_again() {
    for (status, code, later) in [
        (503, Some("service_unavailable"), true),
        (429, Some("rate_limited"), true),
        (403, Some("forbidden"), false),
        (418, Some("teapot"), false),
        (502, None, false),
    ] {
        let run = connected(1, 1, |key| RemoteScenario::failing(key, status, code));
        run.change();
        let before = tree(&run.scratch.0);
        let output = run.publish();
        assert_eq!(output.status.code(), Some(1), "{status}");
        let message = Connected::message(&output);
        assert!(message.contains(&run.remote.address()), "{message}");
        assert!(message.contains(&status.to_string()), "{message}");
        if let Some(code) = code {
            assert!(message.contains(code), "{message}");
        }
        assert_eq!(message.contains("try again later"), later, "{message}");
        assert!(
            message.contains("published only through its remote"),
            "{message}"
        );
        assert_eq!(tree(&run.scratch.0), before);
    }
}

#[test]
fn a_refusal_the_remote_may_lift_is_waited_out_once_where_loft_remote_wait_allows() {
    for (wait, calls) in [(None, 1), (Some("5"), 2), (Some("1"), 1)] {
        let run = connected(1, 1, |key| {
            RemoteScenario::failing(key, 503, Some("service_unavailable")).retry_after("2")
        });
        let env: Vec<(&str, &str)> = wait
            .map(|wait| ("LOFT_REMOTE_WAIT", wait))
            .into_iter()
            .collect();
        let output = run.publish_with(&env);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(run.calls().len(), calls, "{wait:?}");
    }
    // Without `Retry-After`, a refusal is reported without a wait.
    let run = connected(1, 1, |key| {
        RemoteScenario::failing(key, 503, Some("service_unavailable"))
    });
    let output = run.publish_with(&[("LOFT_REMOTE_WAIT", "5")]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(run.calls().len(), 1);
}

#[test]
fn a_timeout_or_wait_that_is_not_whole_seconds_is_refused_before_any_connection() {
    for (name, value) in [("LOFT_REMOTE_TIMEOUT", "soon"), ("LOFT_REMOTE_WAIT", "0")] {
        let run = connected(1, 1, RemoteScenario::accepting);
        run.change();
        let output = run.publish_with(&[(name, value)]);
        assert_eq!(output.status.code(), Some(1));
        let message = Connected::message(&output);
        assert!(message.contains(&format!("{name}={value}")), "{message}");
        assert!(run.remote.requests().is_empty());
    }
}

#[test]
fn a_remote_that_does_not_answer_within_the_timeout_is_abandoned() {
    let run = connected(1, 1, RemoteScenario::silent);
    run.change();
    let started = std::time::Instant::now();
    let output = run.publish_with(&[("LOFT_REMOTE_TIMEOUT", "1")]);
    assert_eq!(output.status.code(), Some(1));
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(Connected::message(&output).contains("cannot be reached"));
}

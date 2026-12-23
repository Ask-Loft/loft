//! `loft yard status` where the person's sign-in turns connected mode on, or is to: what keeps it
//! off, each reason in its own words, which addresses a kept sign-in gives a token for, and what a
//! sign-in that the remote no longer refreshes leaves. The command asks the remote for nothing.

use std::fs;

use serde_json::{Value, json};
use software_plant::YardServer;
use software_plant::yard_server::Behavior;

use super::commands::Change;
use super::{
    MANIFEST, before, covered, kept, manifest, remote, set, sign_in, signed_in, token_requests,
    waiting,
};
use crate::common::remote::signed_in::{keep, sign_ins_file};
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;
use crate::yard::connected::mode::{STAGE_BATCH, connected, flush, put_off_record, write};
use crate::yard::connected::status::{line, status};

/// Both variables, as `missing` names them.
const VARIABLES: [&str; 2] = ["LOFT_YARD_SERVER_ENDPOINT", "LOFT_YARD_SERVER_TOKEN"];

#[test]
fn each_reason_that_keeps_connected_mode_off_is_told_in_words_of_its_own() {
    let remote = remote();
    let at = remote.address();
    let mut yard = Yard::new();
    let unread = sign_ins_file(&yard.scratch).display().to_string();
    let reasons = [
        ("false", Change::Nothing, None),
        (
            "perhaps",
            Change::Nothing,
            Some("git reads the value of `loft.yardServer` as no boolean".to_owned()),
        ),
        (
            "true",
            Change::NoManifest,
            Some("there is no spec/loftspec.yaml to name a remote".to_owned()),
        ),
        (
            "true",
            Change::DamagedManifest,
            Some("spec/loftspec.yaml does not read".to_owned()),
        ),
        (
            "true",
            Change::NoRemote,
            Some(
                "spec/loftspec.yaml names no remote: `loft remote set <address>` names one"
                    .to_owned(),
            ),
        ),
        (
            "true",
            Change::NoSignIns,
            Some(format!(
                "no sign-in to {at} is kept: `loft remote login` signs in to it"
            )),
        ),
        (
            "true",
            Change::NoYardServer,
            Some(format!(
                "the sign-in to {at} covers no Yard Server: `loft remote login` signs in again"
            )),
        ),
        (
            "true",
            Change::SignIns("{"),
            Some(format!("the kept sign-ins in {unread} do not read")),
        ),
    ];
    for (setting, change, why) in reasons {
        sign_in(&yard, &remote, &["yard"]);
        yard = set(yard, setting);
        change.make(&yard, &remote);
        let (text, json) = status(&yard, &[]);
        let expected = why.as_ref().map_or_else(
            || "connected mode: off".to_owned(),
            |why| format!("connected mode: off; {why}"),
        );
        assert_eq!(line(&text, "connected mode"), expected);
        assert_eq!(json["why"], json!(why));
        assert_eq!(json["connected"], false, "{expected}");
        assert_eq!(json.get("endpoint"), None, "{expected}");
        assert_eq!(json["missing"], json!(VARIABLES), "{expected}");
    }
    assert_eq!(remote.requests().len(), 0);
}

#[test]
fn with_one_variable_set_the_other_is_what_is_missing_whatever_the_setting() {
    let yard = set(signed_in(&remote()), "true");
    let (text, json) = status(&yard, &connected("http://127.0.0.1:1")[..1]);
    assert_eq!(
        line(&text, "connected mode"),
        "connected mode: off; LOFT_YARD_SERVER_TOKEN is unset or empty"
    );
    assert_eq!(json["missing"], json!(["LOFT_YARD_SERVER_TOKEN"]));
    assert_eq!(json["why"], "LOFT_YARD_SERVER_TOKEN is unset or empty");
}

#[test]
fn a_remote_s_address_is_named_without_its_user_information_and_escaped() {
    let yard = set(signed_in(&remote()), "true");
    let at = yard.scratch.0.join(MANIFEST);
    for (address, shown) in [
        (
            "https://ada:secret@host.example/doc",
            "https://host.example/doc",
        ),
        (
            "https://host.example/\u{1b}[2J",
            r"https://host.example/\u{1b}[2J",
        ),
    ] {
        fs::write(&at, manifest(Some(address))).unwrap();
        let (text, json) = status(&yard, &[]);
        let why = format!("no sign-in to {shown} is kept: `loft remote login` signs in to it");
        assert_eq!(
            line(&text, "connected mode"),
            format!("connected mode: off; {why}")
        );
        assert_eq!(json["why"], json!(why));
    }
}

#[test]
fn on_through_the_sign_in_status_names_its_yard_server_and_no_token_and_leaves_every_file() {
    let remote = remote();
    let yard = set(signed_in(&remote), "true");
    let server = remote.companion("yard");
    write(&yard, STAGE_BATCH, &[]);
    let record = json!({ &server: put_off_record("") });
    let home = yard.scratch.home();
    fs::write(home.join(".yard/flush.json"), record.to_string()).unwrap();
    let files = snapshot(&home);
    let (text, json) = status(&yard, &[]);
    assert_eq!(
        line(&text, "connected mode"),
        format!("connected mode: on, sending to {server}")
    );
    assert_eq!(line(&text, "waiting"), "waiting: 1 for this address");
    assert_eq!(
        line(&text, "last attempt"),
        "last attempt: 2026-01-01T00:00:00Z sent"
    );
    assert_eq!(
        (&json["connected"], &json["endpoint"], &json["why"]),
        (&json!(true), &json!(server), &Value::Null)
    );
    assert_eq!(json["missing"], json!(VARIABLES));
    let kept = kept(&yard, &remote);
    let covered = &kept["resources"][0]["accessToken"];
    let said = String::from_utf8_lossy(&text.stdout).into_owned() + &json.to_string();
    for token in [&kept["accessToken"], &kept["refreshToken"], covered] {
        assert!(!said.contains(token.as_str().unwrap()), "{said}");
    }
    assert_eq!(remote.requests().len(), 0, "its tokens have expired");
    assert_eq!(snapshot(&home), files);
}

#[test]
fn an_address_that_a_variable_or_a_kept_sign_in_gives_a_token_for_is_sendable_whatever_the_mode() {
    let remote = remote();
    let theirs = remote.companion("yard");
    let named = YardServer::refusing();
    let unknown = "http://127.0.0.1:1";
    let yard = Yard::new();
    covered(&yard, &[&remote], 0);
    waiting(&yard, &remote, 1);
    one_more(&yard, &named);
    one_more(&yard, unknown);
    let sendable = |json: &Value, address: &str| {
        let mut each = json["waiting"]["byAddress"].as_array().unwrap().iter();
        each.find(|one| one["address"] == address).unwrap()["sendable"].clone()
    };
    let both = connected(&named);
    for (variables, expected) in [
        (&both[..], [true, true, false]),
        (&both[..1], [true, false, false]),
        (&[], [true, false, false]),
    ] {
        let (text, json) = status(&yard, variables);
        let said = line(&text, "waiting");
        let (_, nothing) = said.split_once("; nothing sends those for ").unwrap();
        for (address, expected) in [theirs.as_str(), &named, unknown].into_iter().zip(expected) {
            assert_eq!(sendable(&json, address), expected, "{address}: {json}");
            let listed = nothing.split(", ").any(|one| one == address);
            assert_eq!(listed, !expected, "{address}: {said}");
        }
    }
    assert_eq!(remote.requests().len(), 0);
}

/// Puts one more entry, for `endpoint`, into the outbox of `yard`'s machine.
fn one_more(yard: &Yard, endpoint: &str) {
    let stage = uuid::Uuid::new_v4();
    let batch = json!([{"id": format!("s{stage}"), "kind": "stage", "title": "S"}]);
    write(yard, &batch.to_string(), &connected(endpoint));
}

#[test]
fn a_sign_in_the_remote_no_longer_refreshes_leaves_the_mode_on_and_its_words_in_last_attempt() {
    let remote = before(Behavior::Accepting);
    let yard = set(signed_in(&remote), "true");
    let mut lapsed = kept(&yard, &remote);
    lapsed["refreshToken"] = json!("one-the-remote-revoked");
    keep(&yard.scratch, &json!({ remote.address(): lapsed }));
    write(&yard, STAGE_BATCH, &[]);
    let (_, failed) = flush(&yard, &[]);
    let why = failed["errors"][0]["message"].as_str().unwrap();
    let asked = token_requests(&remote);
    let (text, json) = status(&yard, &[]);
    let on = line(&text, "connected mode");
    assert!(on.starts_with("connected mode: on, "), "{on}");
    assert_eq!(line(&text, "waiting"), "waiting: 1 for this address");
    let last = line(&text, "last attempt");
    assert!(last.contains(&format!(" failed: {why}; ")), "{last}");
    for named in [remote.address().as_str(), "`loft remote login`"] {
        assert!(why.contains(named), "{named}: {why}");
    }
    assert_eq!(json["lastAttempt"]["why"], why);
    assert_eq!(json["waiting"]["byAddress"][0]["sendable"], true);
    assert_eq!((asked, remote.requests().len()), (1, 1));
}

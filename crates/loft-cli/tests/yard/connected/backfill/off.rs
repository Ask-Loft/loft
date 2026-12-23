//! Where connected mode is off, `loft yard backfill` puts nothing and says what keeps it off, in
//! the words of `loft yard status`.

use serde_json::{Value, json};

use super::{ADDRESS, backfill, written};
use crate::common::yard::{Yard, document};
use crate::yard::connected::mode::{connected, outbox, run};
use crate::yard::connected::sign_in::commands::Change;
use crate::yard::connected::sign_in::{remote, set, sign_in};

/// What the backfill of `yard` under `variables`, where connected mode is off, says in its one
/// error, having put nothing.
fn refused(yard: &Yard, variables: &[(&'static str, String)]) -> String {
    let (code, done) = backfill(yard, variables);
    assert_eq!((code, &done["outcome"]), (Some(1), &json!("error")));
    assert!(!outbox(yard).exists());
    let errors = done["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    errors[0]["message"].as_str().unwrap().to_owned()
}

/// That the backfill of `yard` under `variables` says the reason `loft yard status` gives.
fn says_as_status(yard: &Yard, variables: &[(&'static str, String)]) {
    let status: Value = document("status", &run(yard, &["status"], variables));
    let why = status["why"].as_str().expect("a reason in words");
    assert_eq!(
        refused(yard, variables),
        format!("connected mode is off: {why}")
    );
}

/// Holds the backfill to the words of `loft yard status` after each of `changes` to a tree that is
/// signed in to a Yard Server and has the setting `true`.
fn after_each(changes: &[Change]) {
    let remote = remote();
    let yard = set(written(), "true");
    for change in changes {
        sign_in(&yard, &remote, &["yard"]);
        change.make(&yard, &remote);
        says_as_status(&yard, &[]);
    }
    assert_eq!(remote.requests().len(), 0);
}

#[test]
fn with_the_setting_unset_or_false_a_backfill_names_the_command_that_sets_it() {
    for yard in [written(), set(written(), "false")] {
        let message = refused(&yard, &[]);
        assert!(
            message.contains("`git config loft.yardServer true`"),
            "{message}"
        );
    }
}

#[test]
fn a_backfill_says_of_a_manifest_that_names_no_remote_what_status_says() {
    after_each(&[
        Change::NoManifest,
        Change::DamagedManifest,
        Change::NoRemote,
    ]);
}

#[test]
fn a_backfill_says_of_a_sign_in_that_covers_no_yard_server_what_status_says() {
    after_each(&[
        Change::NoSignIns,
        Change::NoYardServer,
        Change::SignIns("{"),
    ]);
}

#[test]
fn a_backfill_says_of_the_setting_and_the_variables_what_status_says() {
    says_as_status(&set(written(), "perhaps"), &[]);
    let yard = written();
    let variables = connected(ADDRESS);
    says_as_status(&yard, &variables[..1]);
    says_as_status(&yard, &variables[1..]);
}

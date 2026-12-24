//! What turns connected mode on, and for which address: the sign-in's Yard Server, decided by the
//! tree whose Yard Log is written, or the address of the two variables, which win.

use std::fs;

use serde_json::json;

use super::{addresses, remote, set, signed_in};
use crate::common::remote::signed_in::sign_ins_file;
use crate::common::served::Served;
use crate::common::stderr;
use crate::common::yard::{BRANCH, send};
use crate::yard::connected::mode::{STAGE_BATCH, connected, entries, write};

#[test]
fn a_write_puts_its_versions_for_the_yard_server_the_kept_sign_in_covers() {
    let remote = remote();
    let yard = set(signed_in(&remote), "true");
    let output = write(&yard, STAGE_BATCH, &[]);
    assert_eq!(
        (output.status.code(), stderr(&output).as_str()),
        (Some(0), "")
    );
    assert_eq!(entries(&yard).len(), 1);
    assert_eq!(addresses(&yard), [remote.companion("yard")]);
}

#[test]
fn a_write_asks_the_remote_and_yard_server_nothing_and_leaves_an_expired_sign_in_as_it_is() {
    let remote = remote();
    let yard = set(signed_in(&remote), "true");
    let kept = fs::read(sign_ins_file(&yard.scratch)).unwrap();
    write(&yard, STAGE_BATCH, &[]);
    assert_eq!(entries(&yard).len(), 1);
    assert_eq!(remote.requests().len(), 0);
    assert_eq!(fs::read(sign_ins_file(&yard.scratch)).unwrap(), kept);
}

#[test]
fn both_variables_win_over_the_setting_and_the_sign_in() {
    let remote = remote();
    let named = "http://127.0.0.1:9";
    for value in ["true", "false", "perhaps"] {
        let yard = set(signed_in(&remote), value);
        write(&yard, STAGE_BATCH, &connected(named));
        assert_eq!(addresses(&yard), [named], "{value}");
    }
}

#[test]
fn the_variables_that_name_a_remote_change_nothing_of_the_address() {
    let remote = remote();
    let yard = set(signed_in(&remote), "true");
    let elsewhere = [
        ("LOFT_REMOTE_ENDPOINT", "http://127.0.0.1:9/one".to_owned()),
        ("LOFT_REMOTE_TOKEN", "another-token".to_owned()),
    ];
    write(&yard, STAGE_BATCH, &elsewhere);
    assert_eq!(addresses(&yard), [remote.companion("yard")]);
}

/// The commit the branch stands at once the person answers.
const LATER: &str = "c0ffee11c0ffee11c0ffee11c0ffee11c0ffee11";

#[test]
fn the_person_s_answer_on_the_page_puts_its_versions_for_the_yard_server_of_the_tree() {
    let remote = remote();
    let mut yard = signed_in(&remote);
    send(&yard, "s1");
    // The answer then saves where the branch stands, a version of `git.yaml`.
    yard.git = yard.git.committed(LATER, &[]);
    let yard = set(yard, "true");
    let tree = yard.scratch.0.canonicalize().unwrap();
    let tree = tree.display().to_string();
    let served = Served::start(&yard, &["--tree", &tree]);
    let answer = json!({
        "tree": tree, "branch": BRANCH, "answers": [{ "block": "q1", "labels": ["Top"] }],
    });
    assert_eq!(served.post_as_page("/api/answer", &answer).status, 200);
    assert_eq!(addresses(&yard), [remote.companion("yard")]);
    assert_eq!(remote.requests().len(), 0);
}

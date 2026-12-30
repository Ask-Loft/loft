//! What turns connected mode on, and for which address: the sign-in's Yard Server, decided by the
//! tree whose Yard Log is written, or the address of the two variables, which win.

use std::fs;

use serde_json::json;
use software_plant::remote::Remote;

use super::{addresses, remote, set, signed_in};
use crate::common::remote::signed_in::sign_ins_file;
use crate::common::served::{LOOPBACK, Served, free_port, send_to};
use crate::common::stderr;
use crate::common::yard::{BRANCH, Yard, send};
use crate::yard::connected::mode::{STAGE_BATCH, connected, entries, pairs, run, write};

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

/// The page server a command started by itself, on `port`, stopped when the test ends.
struct Independent<'a>(&'a Yard);

impl Drop for Independent<'_> {
    fn drop(&mut self) {
        let _ = self.0.run(&["stop"]);
    }
}

/// The addresses of the entries that the person's answer on the page puts, in a tree signed in to
/// `remote` with the setting `value`, where the page server is started with the two variables set:
/// in the background by `command`, or else in the foreground.
fn put_from_the_page(remote: &Remote, value: &str, command: Option<&[&str]>) -> Vec<String> {
    let mut yard = signed_in(remote);
    send(&yard, "s1");
    yard.git = yard.git.committed(LATER, &[]);
    let yard = set(yard, value);
    let tree = yard.scratch.0.canonicalize().unwrap().display().to_string();
    let variables = connected("http://127.0.0.1:9");
    let port = free_port();
    let answer = json!({
        "tree": tree, "branch": BRANCH, "answers": [{ "block": "q1", "labels": ["Top"] }],
    });
    let Some(command) = command else {
        let served = Served::start_with(&yard, port, &pairs(&variables), &["--tree", &tree]);
        assert_eq!(served.post_as_page("/api/answer", &answer).status, 200);
        return addresses(&yard);
    };
    let _stopped = Independent(&yard);
    let named = port.to_string();
    let started = run(&yard, &[command, &["--port", &named]].concat(), &variables);
    assert_eq!(started.status.code(), Some(0), "{}", stderr(&started));
    run(
        &yard,
        &[
            "serve",
            "--background",
            "--join",
            "--port",
            &named,
            "--tree",
            &tree,
        ],
        &[],
    );
    let head = format!(
        "POST /api/answer HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\n"
    );
    let answered = send_to((LOOPBACK, port), &head, answer.to_string().as_bytes());
    assert_eq!(answered.status, 200);
    addresses(&yard)
}

#[test]
fn a_page_server_started_with_the_two_variables_puts_entries_only_as_the_tree_s_sign_in_says() {
    let remote = remote();
    let starts: [Option<&[&str]>; 4] = [
        None,
        Some(&["start"]),
        Some(&["serve", "--background", "--join", "--session", "s1"]),
        Some(&["serve", "--background", "--replace"]),
    ];
    for start in starts {
        let covered = put_from_the_page(&remote, "true", start);
        assert_eq!(covered, [remote.companion("yard")], "{start:?}");
        let off = put_from_the_page(&remote, "false", start);
        assert_eq!(off, Vec::<String>::new(), "{start:?}");
    }
}

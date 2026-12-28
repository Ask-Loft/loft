//! The version of a state of a session's file, of `git.yaml` and of the passport: its key is made
//! from what the state says. Each key written out here was worked out from the rule, apart from
//! the code: the time in milliseconds, the version, the format's number or the root's revision, the
//! variant and the first 62 bits of the SHA-256 digest of the record without the key.

use serde_json::json;
use yardlog::codec::connected::batch::{git_record, passport, root_record, session_record};
use yardlog::codec::connected::state::{Stated, of_git, of_root, of_session};
use yardlog::{Key, YardLog, YardLogKey};

use crate::common::{at, context, main_agent, opened, other_session, write};

fn yard_log() -> YardLogKey {
    YardLogKey::new(Key::parse("00000000-0000-7000-8000-0000000000aa").unwrap())
}

/// The state of session `s1`'s totals file `file`.
fn totals(file: &str) -> Stated {
    of_session(yard_log(), "s1", "tokens", file.as_bytes()).unwrap()
}

fn activity(file: &str) -> Stated {
    of_session(yard_log(), "s1", "activity", file.as_bytes()).unwrap()
}

/// A totals file of the format `n` whose last event ended at `ended`.
fn numbered(n: u32, ended: &str) -> String {
    format!("format: yardtokens/{n}\nlastEnded: {ended}\n")
}

fn position(at: &str) -> String {
    let head = "1".repeat(40);
    format!(
        "format: yardgit/1\nbranch: feat/x\nhead: \"{head}\"\nbase: develop\nmergeBase: null\nat: {at}\n"
    )
}

fn git(at: &str) -> Stated {
    of_git(yard_log(), position(at).as_bytes()).unwrap()
}

/// Yard Log opened under the key of these tests, at revision `revision`.
fn root(revision: u64) -> YardLog {
    let mut log = opened();
    log.root.key = yard_log();
    log.root.revision = revision;
    log
}

const NOON: &str = "2026-10-22T12:00:00Z";
const LATER: &str = "2026-10-22T12:00:01Z";

/// The 12 bits after a key's time, in hexadecimal.
fn middle(stated: &Stated) -> String {
    stated.key.to_string()[15..18].to_owned()
}

/// The key's text before and after its last 62 bits begin.
fn halves(stated: &Stated) -> (String, String) {
    let text = stated.key.to_string();
    (text[..18].to_owned(), text[19..].to_owned())
}

#[test]
fn a_totals_file_s_key_holds_its_last_ended_its_format_and_the_digest_of_its_record() {
    let file =
        "format: yardtokens/3\nsession: s1\nlastEnded: 2026-10-22T12:00:00Z\ntokens:\n  input: 1\n";
    assert_eq!(
        totals(file).key.to_string(),
        "01a1637b-7e00-7003-89a6-7d8828095d54"
    );
}

#[test]
fn a_session_file_that_names_no_format_is_of_its_first() {
    let file = "session: s1\nlastEnded: 2026-10-22T12:00:00Z\n";
    assert_eq!(
        totals(file).key.to_string(),
        "01a1637b-7e00-7001-ba9c-9274edf31901"
    );
}

#[test]
fn an_activity_file_s_key_holds_the_digest_of_the_cleaned_record() {
    let file = "session: s1\nlastEnded: 2026-10-22T12:00:00Z\ncwd: /Users/ada/shelf\n";
    let stated = activity(file);
    assert_eq!(
        stated.key.to_string(),
        "01a1637b-7e00-7001-bfc1-3007a746e13a"
    );
    assert_eq!(stated, activity(&file.replace("ada", "nina")));
}

#[test]
fn the_key_of_git_yaml_holds_its_at_its_format_and_the_digest_of_its_record() {
    assert_eq!(
        git(NOON).key.to_string(),
        "01a1637b-7e00-7001-b8b0-cca871240ef1"
    );
}

#[test]
fn the_passport_s_key_holds_the_latest_act_s_time_the_revision_and_the_digest_of_its_record() {
    let mut log = root(7);
    // The Acts are not in the order of their times, as after a merge.
    for seconds in [5, 2] {
        let mut act = log.root.opened.clone();
        act.at = at(seconds);
        log.root.acts.push(act);
    }
    assert_eq!(
        of_root(&log.root).key.to_string(),
        "01a1637b-9188-7007-ac9b-b4c1a34a41b9"
    );
}

#[test]
fn the_passport_s_key_of_a_root_that_lists_no_act_holds_the_time_it_was_opened() {
    let opened = of_root(&root(1).root);
    assert_eq!(opened.key.to_string()[..18], *"01a1637b-7e00-7001");
}

#[test]
fn the_passport_s_key_of_a_root_a_merge_left_to_be_settled_holds_the_latest_act_s_time_a_second_on()
{
    let mut log = root(7);
    let mut act = log.root.opened.clone();
    act.at = at(5);
    log.root.acts.push(act);
    let settled = of_root(&log.root);
    log.root.unsettled_since = Some(6);
    let merged = of_root(&log.root);
    assert_eq!(settled.key.to_string()[..18], *"01a1637b-9188-7007");
    assert_eq!(merged.key.to_string()[..18], *"01a1637b-9570-7007");
    assert_eq!(merged, of_root(&log.root), "one state gives one key");
}

#[test]
fn a_number_of_4096_or_more_is_4095_in_the_key() {
    assert_eq!(
        totals(&numbered(4096, NOON)).key.to_string(),
        "01a1637b-7e00-7fff-b939-71bca2f155b4"
    );
    for (n, held) in [(4094, "ffe"), (4095, "fff"), (70_000, "fff")] {
        assert_eq!(middle(&totals(&numbered(n, NOON))), held, "{n}");
        assert_eq!(middle(&of_root(&root(u64::from(n)).root)), held, "{n}");
    }
    assert_eq!(middle(&of_root(&root(u64::MAX).root)), "fff");
}

#[test]
fn of_two_states_the_one_with_the_later_time_has_the_greater_key() {
    // The earlier one is of a greater format or revision, which counts only at one time.
    assert!(totals(&numbered(9, NOON)).key < totals(&numbered(1, LATER)).key);
    assert!(git(NOON).key < git(LATER).key);
    let (mut earlier, mut later) = (root(9), root(1));
    earlier.root.opened.at = at(0);
    later.root.opened.at = at(1);
    assert!(of_root(&earlier.root).key < of_root(&later.root).key);
}

#[test]
fn of_two_states_of_one_time_the_one_of_the_greater_format_or_revision_has_the_greater_key() {
    assert!(totals(&numbered(2, NOON)).key < totals(&numbered(3, NOON)).key);
    assert!(of_root(&root(2).root).key < of_root(&root(3).root).key);
}

#[test]
fn a_letter_changed_in_the_contents_changes_the_last_62_bits_alone() {
    let file = |name: &str| format!("{}host: {name}\n", numbered(3, NOON));
    let (one, other) = (totals(&file("codex")), totals(&file("coden")));
    assert_eq!(halves(&one).0, halves(&other).0);
    assert_ne!(halves(&one).1, halves(&other).1);
    assert_eq!(one, totals(&file("codex")));
}

#[test]
fn a_state_s_record_is_the_one_a_write_sends_under_that_key() {
    let file = numbered(3, NOON);
    let stated = totals(&file);
    let sent = session_record(yard_log(), "s1", "tokens", stated.key, file.as_bytes());
    assert_eq!(Some(stated.record), sent);
    let stated = git(NOON);
    let sent = git_record(yard_log(), stated.key, position(NOON).as_bytes());
    assert_eq!(Some(stated.record), sent);
    let log = root(1);
    let stated = of_root(&log.root);
    let sent = root_record(yard_log(), stated.key, &passport(&log.root));
    assert_eq!(stated.record, sent);
}

#[test]
fn a_session_file_with_no_time_or_of_another_format_gives_no_version_and_says_why() {
    for (file, why) in [
        ("", "the file is empty"),
        ("- s1\n", "mapping"),
        ("session: [s1, s2]\n", "tokens/s1.yaml"),
        ("session: s1\n", "lastEnded"),
        ("lastEnded: yesterday\n", "yesterday"),
        (
            "format: other/1\nlastEnded: 2026-10-22T12:00:00Z\n",
            "other/1",
        ),
        (
            "format: yardtokens/03\nlastEnded: 2026-10-22T12:00:00Z\n",
            "yardtokens/03",
        ),
    ] {
        let error = of_session(yard_log(), "s1", "tokens", file.as_bytes()).unwrap_err();
        assert_eq!(error.file, "tokens/s1.yaml");
        assert!(error.to_string().contains(why), "{file:?}: {error}");
    }
}

#[test]
fn a_git_yaml_of_another_format_gives_no_version_and_says_why() {
    let file = position(NOON).replace("yardgit/1", "yardgit/2");
    let error = of_git(yard_log(), file.as_bytes()).unwrap_err();
    assert!(error.to_string().contains("yardgit/2"), "{error}");
}

#[test]
fn the_passport_s_key_grows_with_each_write_of_yard_log() {
    let mut log = root(0);
    let mut last = of_root(&log.root).key;
    for (n, who) in [(1, main_agent()), (2, other_session())] {
        let batch = json!([{"id": format!("s{n}"), "kind": "stage", "title": "S"}]);
        write(&mut log, &batch, &context(&who, n));
        let key = of_root(&log.root).key;
        assert!(key > last);
        last = key;
    }
}

//! What Yard Server refused, taken back from `dead/` into the outbox: each entry there for the
//! outbox's own address, with the reason kept beside it gone, and nothing else that lies there.

use std::collections::BTreeMap;
use std::fs;

use super::batches::name;
use super::history::files;
use super::{ENDPOINT, entry, outbox, padded};
use crate::common::Scratch;

const ELSEWHERE: &str = "https://elsewhere.example";

/// Puts `text` into `dead/` as the file of the entry `n`, with a reason beside it.
fn refused(scratch: &Scratch, n: u32, text: &str) {
    let path = format!(".yard/outbox/dead/{}", name(n));
    scratch.put(&path, text);
    scratch.put(&format!("{path}.reason"), "refused too_old\n");
}

/// Puts `text` into the outbox as the file of the entry `n`.
fn waits(scratch: &Scratch, n: u32, text: &str) {
    scratch.put(&format!(".yard/outbox/{}", name(n)), text);
}

/// Every file of the outbox and of `dead/`, by its path from the outbox.
fn held(scratch: &Scratch) -> BTreeMap<String, String> {
    files(&scratch.0.join(".yard/outbox"))
        .into_iter()
        .map(|(path, bytes)| (path, String::from_utf8(bytes).unwrap()))
        .collect()
}

#[test]
fn an_entry_taken_back_is_in_the_outbox_again_and_gone_from_dead_with_its_reason() {
    let scratch = Scratch::new();
    let entries = [1, 2].map(|n| (name(n), entry(ENDPOINT, n, 1)));
    for (n, (_, text)) in (1..).zip(&entries) {
        refused(&scratch, n, text);
    }
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 2);
    assert_eq!(held(&scratch), BTreeMap::from(entries));
}

#[test]
fn an_entry_whose_move_was_cut_short_before_its_reason_was_written_is_taken_back_too() {
    let scratch = Scratch::new();
    refused(&scratch, 1, &entry(ENDPOINT, 1, 1));
    let reason = format!(".yard/outbox/dead/{}.reason", name(1));
    fs::remove_file(scratch.0.join(reason)).unwrap();
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 1);
    assert_eq!(
        held(&scratch),
        BTreeMap::from([(name(1), entry(ENDPOINT, 1, 1))])
    );
}

#[cfg(unix)]
#[test]
fn an_entry_that_cannot_be_moved_into_the_outbox_stays_in_dead_with_its_reason() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new();
    refused(&scratch, 1, &entry(ENDPOINT, 1, 1));
    let before = held(&scratch);
    // The outbox takes no file, and its `dead/` still does.
    let dir = scratch.0.join(".yard/outbox");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let taken = outbox(&scratch, ENDPOINT).take_back();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let error = taken.unwrap_err().to_string();
    // The error is that of the move, which names the entry.
    assert!(error.contains(&name(1)), "{error}");
    assert!(!error.contains("reason"), "{error}");
    assert_eq!(held(&scratch), before);
}

#[test]
fn an_entry_for_another_address_one_of_a_newer_format_and_a_file_that_is_no_entry_stay_in_dead() {
    let scratch = Scratch::new();
    refused(&scratch, 1, &entry(ELSEWHERE, 1, 1));
    refused(&scratch, 2, &entry(ENDPOINT, 2, 2));
    refused(&scratch, 3, "{not json");
    // An entry named by another version's key is none.
    refused(&scratch, 4, &entry(ENDPOINT, 5, 1));
    let before = held(&scratch);
    assert_eq!(before.len(), 8, "four files, each with its reason");
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 0);
    assert_eq!(held(&scratch), before);
}

#[test]
fn an_entry_whose_version_waits_for_another_address_or_in_a_newer_format_stays_in_dead() {
    let scratch = Scratch::new();
    for (n, waiting) in [(1, entry(ELSEWHERE, 1, 1)), (2, entry(ENDPOINT, 2, 2))] {
        refused(&scratch, n, &entry(ENDPOINT, n, 1));
        waits(&scratch, n, &waiting);
    }
    let before = held(&scratch);
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 0);
    assert_eq!(held(&scratch), before);
}

#[test]
fn an_entry_that_waits_already_stays_as_it_is_and_the_refused_one_goes_and_counts() {
    let scratch = Scratch::new();
    let later = padded(ENDPOINT, 1, 1, " put later");
    refused(&scratch, 1, &entry(ENDPOINT, 1, 1));
    waits(&scratch, 1, &later);
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 1);
    assert_eq!(held(&scratch), BTreeMap::from([(name(1), later)]));
}

#[test]
fn an_entry_taken_back_replaces_a_file_under_its_name_that_is_no_entry() {
    let scratch = Scratch::new();
    refused(&scratch, 1, &entry(ENDPOINT, 1, 1));
    waits(&scratch, 1, "{not json");
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 1);
    assert_eq!(
        held(&scratch),
        BTreeMap::from([(name(1), entry(ENDPOINT, 1, 1))])
    );
}

#[test]
fn with_nothing_refused_nothing_is_taken_back_and_no_outbox_is_made() {
    let scratch = Scratch::new();
    assert_eq!(outbox(&scratch, ENDPOINT).take_back().unwrap(), 0);
    assert!(!scratch.0.join(".yard").exists());
}

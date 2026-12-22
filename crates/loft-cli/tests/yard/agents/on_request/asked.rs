//! `~/.yard/asked.json`, the sessions that asked for Yard where `loft.yard` is `request`: each with
//! the time it first asked, by the first session of its chain, for 90 days.

use std::fs;

use serde_json::json;
use software_plant::Clock;

use super::{asks, loads, on_request, submits};
use crate::common::EPOCH;
use crate::common::yard::claude::hook;
use crate::common::yard::{EPOCH_TEXT, Yard};

const DAY: u64 = 24 * 60 * 60;

#[test]
fn a_session_that_asks_is_kept_with_the_time_it_asked_and_asking_again_changes_nothing() {
    let mut yard = on_request(Yard::new());
    asks(&yard, "s1");
    assert_eq!(yard.home_file("asked.json"), json!({"s1": EPOCH_TEXT}));
    let path = yard.scratch.home().join(".yard/asked.json");
    let written = fs::metadata(&path).unwrap().modified().unwrap();
    yard.clock = Clock::fixed(EPOCH + DAY);
    for again in [
        submits(&yard, "s1", "/loft:assembly"),
        loads(&yard, "s1", "loft:assembly"),
    ] {
        hook(&yard, &again, None);
    }
    assert_eq!(yard.home_file("asked.json"), json!({"s1": EPOCH_TEXT}));
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), written);
}

#[test]
fn a_session_that_continues_another_asks_for_the_first_session_of_its_chain() {
    let yard = on_request(Yard::new());
    let continued = yard.run(&["continue", "--session", "s2", "--from", "s1"]);
    assert!(continued.status.success());
    asks(&yard, "s2");
    assert_eq!(yard.home_file("asked.json"), json!({"s1": EPOCH_TEXT}));
}

#[test]
fn a_session_that_asked_more_than_90_days_before_another_asks_is_dropped() {
    let mut yard = on_request(Yard::new());
    asks(&yard, "s1");
    yard.clock = Clock::fixed(EPOCH + 90 * DAY);
    asks(&yard, "s2");
    let kept = yard.home_file("asked.json");
    assert_eq!(kept.as_object().unwrap().len(), 2, "{kept}");
    yard.clock = Clock::fixed(EPOCH + 90 * DAY + 1);
    asks(&yard, "s3");
    let kept = yard.home_file("asked.json");
    assert_eq!(
        kept.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["s2", "s3"]
    );
}

//! `~/.yard/unheard.json`: each stretch of 60 seconds or more for which a session went unheard
//! before it was heard again, kept for 90 days and the latest 50 of each session.

use std::fs;

use serde_json::{Value, json};

use crate::common::yard::Yard;
use crate::common::{EPOCH, served};

/// The seconds 90 days last.
const KEPT: u64 = 90 * 24 * 60 * 60;

/// The time `seconds` after [`EPOCH`], as Yard's files write it.
fn text(seconds: u64) -> String {
    let at = yardlog::Time::from_unix_seconds(EPOCH + seconds).unwrap();
    at.to_string()
}

fn silence(since: u64, until: u64) -> Value {
    json!({ "since": text(since), "until": text(until) })
}

/// `session` is heard `seconds` after [`EPOCH`], and recorded so.
fn hear(yard: &mut Yard, session: &str, seconds: u64) {
    served::hear(yard, session, seconds);
    let heard = &yard.home_file("sessions.json")[session];
    assert_eq!(heard, &json!(text(seconds)));
}

/// Keeps `silences` in `unheard.json`, as earlier beats left them.
fn keep(yard: &Yard, silences: &Value) {
    let home = yard.scratch.home().join(".yard");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("unheard.json"), silences.to_string()).unwrap();
}

#[test]
fn each_stretch_of_60_seconds_or_more_a_session_went_unheard_is_kept_once_it_is_heard_again() {
    let mut yard = Yard::new();
    let kept = yard.scratch.home().join(".yard/unheard.json");
    hear(&mut yard, "s1", 0);
    hear(&mut yard, "s1", 59);
    assert!(!kept.exists(), "a beat 59 seconds after the last");
    hear(&mut yard, "s1", 59 + 60);
    let first = silence(59, 119);
    assert_eq!(yard.home_file("unheard.json"), json!({ "s1": [first] }));
    hear(&mut yard, "s2", 130);
    hear(&mut yard, "s1", 500);
    hear(&mut yard, "s2", 505);
    let both = json!({ "s1": [first, silence(119, 500)], "s2": [silence(130, 505)] });
    assert_eq!(yard.home_file("unheard.json"), both);
}

#[test]
fn the_latest_50_stretches_of_a_session_are_kept_for_90_days_after_it_was_heard_again() {
    let mut yard = Yard::new();
    yard.heard(&[("s1", &text(KEPT))]);
    let many = |count: u64| -> Vec<Value> {
        let start = |each| KEPT - 100_000 + each * 100;
        (0..count)
            .map(|each| silence(start(each), start(each) + 70))
            .collect()
    };
    let (old, limit) = (silence(0, 99), silence(0, 100));
    keep(
        &yard,
        &json!({ "s1": many(50), "s2": [old, limit], "s3": [old] }),
    );
    hear(&mut yard, "s1", KEPT + 100);
    let left = yard.home_file("unheard.json");
    let latest = [&many(50)[1..], &[silence(KEPT, KEPT + 100)]].concat();
    assert_eq!(left["s1"], json!(latest));
    assert_eq!(left["s2"], json!([limit]), "90 days, and a second more");
    assert!(left.get("s3").is_none(), "{left}");
}

#[test]
fn a_stretch_kept_before_the_session_was_recorded_as_heard_is_kept_once_with_its_later_end() {
    let mut yard = Yard::new();
    yard.heard(&[("s1", &text(0))]);
    // A command that kept the stretch and then failed to record the beat left this.
    keep(&yard, &json!({ "s1": [silence(0, 100)] }));
    hear(&mut yard, "s1", 105);
    let kept = json!({ "s1": [silence(0, 105)] });
    assert_eq!(yard.home_file("unheard.json"), kept);
}

#[test]
fn a_record_of_the_stretches_that_cannot_be_read_or_written_keeps_no_session_from_being_heard() {
    let mut yard = Yard::new();
    yard.heard(&[("s1", &text(0))]);
    let kept = yard.scratch.home().join(".yard/unheard.json");
    fs::create_dir(&kept).unwrap();
    hear(&mut yard, "s1", 500);
    fs::remove_dir(&kept).unwrap();
    hear(&mut yard, "s1", 900);
    let kept = json!({ "s1": [silence(500, 900)] });
    assert_eq!(yard.home_file("unheard.json"), kept, "the next is kept");
}

#[test]
fn a_record_of_the_stretches_that_does_not_read_keeps_no_session_from_being_heard() {
    let mut yard = Yard::new();
    yard.heard(&[("s1", &text(0))]);
    keep(&yard, &json!("no object"));
    hear(&mut yard, "s1", 100);
    let kept = json!({ "s1": [silence(0, 100)] });
    assert_eq!(yard.home_file("unheard.json"), kept);
}

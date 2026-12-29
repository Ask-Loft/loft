//! The interruption a merge ends: where the last of an Assembly's agents was heard well before its
//! merge, every way of recording the merge records the pause between the two, so that the idle
//! time until the merge is paused and not at work, though a session is heard again before then.

use serde_json::Value;
use software_plant::Clock;

use super::{
    approved_to_ship, last_cycle, merged_by, on_its_base, page_read, paths, pr, publish, read_at,
};
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::yard::{Yard, document};

/// When session `s1` was last heard: 300 seconds after the epoch the Assembly was made at.
const HEARD: &str = "2026-01-01T00:05:00Z";

/// When the Assembly was merged, in seconds after that epoch: fifteen hours.
const MERGED: u64 = 54_000;

/// An Assembly at Ship whose only session was last heard at [`HEARD`].
fn left_idle() -> Yard {
    let yard = approved_to_ship();
    yard.heard(&[("s1", HEARD)]);
    yard
}

/// Session `s1` is heard `seconds` after that epoch, as its adapter joins the page server.
fn heard_again(yard: &mut Yard, seconds: u64) {
    yard.clock = Clock::fixed(EPOCH + seconds);
    drop(Served::start(yard, &["--session", "s1"]));
}

/// Asserts that the Assembly `read` gives was at work until [`HEARD`], and paused by one
/// interruption, which the record of the merge recorded, from then until [`MERGED`].
fn paused_until_the_merge(read: &Value) {
    let assembly = &read["yardLog"]["assembly"];
    let ship = last_cycle(read);
    assert_eq!(ship["end"]["how"], "merged", "{assembly}");
    assert_eq!(ship["atWork"], 300, "{ship}");
    assert_eq!(ship["paused"], MERGED - 300, "{ship}");
    let pauses = assembly["pauses"].as_array().unwrap();
    assert_eq!(pauses.len(), 1, "{assembly}");
    assert_eq!(pauses[0]["cause"], "interruption");
    assert_eq!(pauses[0]["since"], HEARD);
    assert_eq!(pauses[0]["resumed"]["act"], assembly["merged"]["act"]);
}

#[test]
fn a_read_that_records_a_merge_records_the_interruption_it_ended_once() {
    let mut yard = left_idle();
    merged_by(&mut yard, "5e5e5e5", EPOCH + MERGED);
    let read = read_at(&mut yard, MERGED + 100);
    paused_until_the_merge(&read);
    let later = read_at(&mut yard, MERGED + 90_000);
    paused_until_the_merge(&later);
    assert_eq!(later["revision"], read["revision"]);
}

#[test]
fn a_session_heard_again_after_the_merge_changes_nothing_of_the_interruption_the_merge_ended() {
    let mut yard = left_idle();
    merged_by(&mut yard, "5e5e5e5", EPOCH + MERGED);
    heard_again(&mut yard, MERGED + 100);
    paused_until_the_merge(&read_at(&mut yard, MERGED + 110));
}

#[test]
fn a_session_heard_again_on_closed_yard_log_before_its_merge_changes_nothing_of_the_interruption() {
    let mut yard = left_idle();
    yard.clock = Clock::fixed(EPOCH + 200);
    let closed = document("close", &yard.run(&["close", "--session", "s1"]));
    assert_eq!(closed["outcome"], "closed", "{closed}");
    heard_again(&mut yard, 20_000);
    merged_by(&mut yard, "5e5e5e5", EPOCH + MERGED);
    paused_until_the_merge(&read_at(&mut yard, MERGED + 110));
}

#[test]
fn a_publish_from_the_base_branch_that_records_a_merge_records_the_interruption_it_ended() {
    let mut yard = left_idle();
    let paths = paths(&yard);
    on_its_base(&mut yard, &paths, "4e4e4e4", EPOCH + MERGED);
    yard.clock = Clock::fixed(EPOCH + MERGED + 100);
    let (output, recorded) = publish(&yard, &paths.branch);
    assert!(output.status.success(), "{recorded}");
    paused_until_the_merge(&page_read(&yard, &paths.branch));
}

#[test]
fn a_pull_request_recorded_as_merged_records_the_interruption_its_merge_ended() {
    let mut yard = left_idle();
    yard.clock = Clock::fixed(EPOCH + MERGED + 100);
    let merge = ["--merge-commit", "abcdef1", "--merged-at"];
    let merge = [&merge[..], &["2026-01-01T15:00:00Z"]].concat();
    let (output, recorded) = pr(&yard, "merged", &merge);
    assert!(output.status.success(), "{recorded}");
    paused_until_the_merge(&yard.read("s1", &[]));
}

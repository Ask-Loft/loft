//! The interruption a merge or a drop ends: where the last of an Assembly's agents was heard well
//! before its merge, every way of recording the merge records the pause between the two, so that
//! the idle time until the merge is paused and not at work, though a session is heard again before
//! then. A drop does the same.

use serde_json::{Value, json};
use software_plant::Clock;

use super::{
    approved_to_ship, closed, dropped, last_cycle, merged_by, on_its_base, page_read, paths, pr,
    publish, read_at,
};
use crate::common::EPOCH;
use crate::common::served::{Served, hear};
use crate::common::yard::Yard;
use crate::common::yard::events::{event, post};
use crate::yard::assembly::started;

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

/// Asserts that the Assembly `read` gives was at work until [`HEARD`], and paused by one
/// interruption, which the record of the merge recorded, from then until [`MERGED`].
fn paused_until_the_merge(read: &Value) {
    paused_until_it_ended(read, "merged");
}

/// Asserts that the Assembly `read` gives ended as `how`, `merged` or `dropped`, at [`MERGED`], at
/// work until [`HEARD`] and paused from then on by one interruption, which the record of its end
/// recorded.
fn paused_until_it_ended(read: &Value, how: &str) {
    let assembly = &read["yardLog"]["assembly"];
    let ship = last_cycle(read);
    assert_eq!(ship["end"]["how"], how, "{assembly}");
    assert_eq!(ship["atWork"], 300, "{ship}");
    assert_eq!(ship["paused"], MERGED - 300, "{ship}");
    let pauses = assembly["pauses"].as_array().unwrap();
    assert_eq!(pauses.len(), 1, "{assembly}");
    assert_eq!(pauses[0]["cause"], "interruption");
    assert_eq!(pauses[0]["since"], HEARD);
    assert_eq!(pauses[0]["resumed"]["act"], assembly[how]["act"]);
}

#[test]
fn a_drop_records_the_interruption_it_ended_once_whether_or_not_an_agent_closed_yard_log_before() {
    for closed_first in [false, true] {
        let mut yard = started();
        if closed_first {
            yard.clock = Clock::fixed(EPOCH + 200);
            closed(&yard);
        }
        yard.heard(&[("s1", HEARD)]);
        yard.clock = Clock::fixed(EPOCH + MERGED);
        let (output, drop) = dropped(&yard, &["Not wanted."]);
        assert!(output.status.success(), "{drop}");
        let read = read_at(&mut yard, MERGED + 90_000);
        paused_until_it_ended(&read, "dropped");
    }
}

#[test]
fn the_interruption_a_drop_ended_names_the_model_of_the_session_that_recorded_the_drop() {
    let mut yard = started();
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let request = json!({"model": "claude-opus-5-5", "tokens": {"input": 1, "output": 1}});
    post(&served, &[event(&yard, "request", 1, &request)]);
    drop(served);
    yard.heard(&[("s1", HEARD)]);
    yard.clock = Clock::fixed(EPOCH + MERGED);
    let (output, recorded) = dropped(&yard, &["Not wanted."]);
    assert!(output.status.success(), "{recorded}");
    let read = yard.read("s1", &[]);
    let pauses = &read["yardLog"]["assembly"]["pauses"];
    assert_eq!(pauses[0]["resumed"]["model"], "claude-opus-5-5", "{pauses}");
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
    hear(&mut yard, "s1", MERGED + 100);
    paused_until_the_merge(&read_at(&mut yard, MERGED + 110));
}

#[test]
fn a_session_heard_again_on_closed_yard_log_before_its_merge_changes_nothing_of_the_interruption() {
    let mut yard = left_idle();
    yard.clock = Clock::fixed(EPOCH + 200);
    closed(&yard);
    hear(&mut yard, "s1", 20_000);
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

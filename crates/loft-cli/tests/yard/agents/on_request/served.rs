//! The sessions that need not ask where `loft.yard` is `request`: one that wrote Yard Log, one on
//! a branch whose Assembly is under way, and one that continues a session that asked. A plain Yard
//! Log and an Assembly that ended leave every other session waiting.

use serde_json::json;

use super::{asks, on_request, submits, waits};
use crate::common::Scratch;
use crate::common::yard::claude::{context, hook, input};
use crate::common::yard::{ASK, Yard};
use crate::yard::assembly::endings::{approved_to_ship, dropped, merged_into_base, pr};
use crate::yard::assembly::started_with;

#[test]
fn a_session_that_wrote_yard_log_in_its_worktree_is_served_without_asking() {
    let yard = on_request(Yard::new());
    yard.write("s1", ASK, &[]);
    assert!(!waits(&yard, "s1"));
    assert!(waits(&yard, "s2"));
}

#[test]
fn a_session_that_wrote_yard_log_in_another_worktree_is_served_without_asking() {
    let yard = on_request(Yard::new());
    let there = Scratch::empty();
    yard.write("s1", ASK, &["--tree", &there.0.display().to_string()]);
    assert!(!waits(&yard, "s1"));
    assert!(waits(&yard, "s2"));
}

#[test]
fn a_session_on_a_branch_whose_assembly_is_under_way_is_served_even_while_it_is_paused() {
    let yard = on_request(started_with(Yard::new()));
    assert!(!waits(&yard, "s2"));
    let paused = yard.run(&["assembly", "pause", "--session", "s1"]);
    assert!(paused.status.success());
    assert!(!waits(&yard, "s3"));
}

#[test]
fn a_session_on_a_branch_whose_assembly_was_dropped_or_shipped_waits() {
    let was_dropped = started_with(Yard::new());
    let (output, closed) = dropped(&was_dropped, &["No longer wanted."]);
    assert!(output.status.success(), "{closed}");
    assert!(waits(&on_request(was_dropped), "s2"), "dropped");

    let shipped = approved_to_ship();
    let merge = ["--merge-commit", "m3m3m3m", "--merged-at"];
    let merge = [&merge[..], &["2026-01-02T00:00:00Z"]].concat();
    let (output, recorded) = pr(&shipped, "merged", &merge);
    assert!(output.status.success(), "{recorded}");
    assert!(waits(&on_request(shipped), "s2"), "recorded as merged");

    let mut held = started_with(Yard::new());
    merged_into_base(&mut held);
    assert!(waits(&on_request(held), "s2"), "held by the base branch");
}

#[test]
fn a_session_on_a_branch_that_holds_a_plain_yard_log_waits() {
    let yard = on_request(Yard::new());
    yard.write("s0", ASK, &[]);
    assert!(waits(&yard, "s1"));
}

#[test]
fn a_session_that_continues_one_that_asked_is_served_from_its_start() {
    let yard = on_request(Yard::new());
    asks(&yard, "s1");
    let mut ended = input(&yard, "SessionEnd", "s1");
    ended["reason"] = json!("clear");
    hook(&yard, &ended, Some("4242"));
    let mut cleared = input(&yard, "SessionStart", "s2");
    cleared["source"] = json!("clear");
    let briefed = hook(&yard, &cleared, Some("4242"));
    assert!(
        context(&briefed).is_some_and(|text| text.contains("no Yard Log yet")),
        "{briefed}"
    );
    // The next session of the chain needs no hand-off: the first one's asking holds for it.
    assert!(!waits(&yard, "s2"));
    let mut resumed = input(&yard, "SessionStart", "s1");
    resumed["source"] = json!("resume");
    let briefed = hook(&yard, &resumed, None);
    assert!(
        context(&briefed).is_some_and(|text| text.contains("no Yard Log yet")),
        "{briefed}"
    );
}

#[test]
fn a_session_that_asks_leaves_every_other_session_waiting() {
    let yard = on_request(Yard::new());
    asks(&yard, "s1");
    assert!(!waits(&yard, "s1"));
    assert!(waits(&yard, "s2"));
    let other = hook(&yard, &submits(&yard, "s2", "Fix the shelf."), None);
    assert_eq!(other["hookOutput"], json!({}));
}

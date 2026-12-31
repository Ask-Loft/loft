//! Dropping an Assembly through `loft yard close --drop`: the close withdraws every open
//! submission and records the drop with the person's reason, the branch's head and the station
//! it was at, and the cycle ends as dropped. A dropped Assembly reads as dropped even once the
//! base branch holds it, refuses writes and answers as closed Yard Log does, and takes only the
//! closing of its pull request. Yard Log an agent closed already takes the drop too, and keeps that
//! close. A drop of a plain Yard Log, with no reason or of an Assembly that has ended changes no
//! file.

use serde_json::json;
use software_plant::Clock;

use super::{approved_to_ship, closed, dropped, last_cycle, merged_into_base, pr, says_shipped};
use crate::common::EPOCH;
use crate::common::snapshot::snapshot;
use crate::common::yard::{ASK, Yard, document};
use crate::yard::assembly::{ASK_AT_ORDER, STARTED, assembly, started};

#[test]
fn an_assembly_whose_agent_closed_yard_log_is_dropped_at_its_station_keeping_the_agent_s_close() {
    let pull_open = approved_to_ship();
    pr(&pull_open, "open", &[]);
    for (mut yard, station) in [(started(), "order"), (pull_open, "ship")] {
        closed(&yard);
        let closed = yard.read("s1", &[])["yardLog"]["closed"].clone();
        yard.clock = Clock::fixed(EPOCH + 5_000);
        let (output, drop) = dropped(&yard, &["The forge closed it."]);
        assert!(output.status.success(), "{drop}");
        assert_eq!(drop["outcome"], "dropped", "{drop}");
        assert_eq!(drop["dropped"]["station"], station, "{drop}");
        assert_eq!(drop["dropped"]["head"], STARTED, "{drop}");
        let read = yard.read("s1", &[]);
        assert_eq!(read["yardLog"]["closed"], closed, "the close is kept");
        assert_eq!(read["yardLog"]["closedBy"], "agent");
        let assembly = &read["yardLog"]["assembly"];
        assert_eq!(assembly["state"], "dropped", "{assembly}");
        assert_eq!(assembly["station"], station, "{assembly}");
        let held = &assembly["dropped"];
        assert_eq!(held["reason"], "The forge closed it.", "{held}");
        assert_eq!(held["act"]["at"], "2026-01-01T01:23:20Z", "{held}");
        let end = &last_cycle(&read)["end"];
        assert_eq!(end["how"], "dropped", "{end}");
        assert_eq!(end["act"], held["act"], "{end}");
    }
}

#[test]
fn a_drop_tells_the_person_its_own_revision_whether_or_not_an_agent_closed_yard_log_before() {
    for closed_first in [false, true] {
        let yard = started();
        if closed_first {
            closed(&yard);
        }
        let args = ["yard", "close", "--session", "s1", "--drop", "Not wanted."];
        let output = (yard.scratch).loft_with(&args, Some(&yard.git), &yard.clock);
        let act = &assembly(&yard)["dropped"]["act"];
        let said = format!(
            "Dropped the Assembly at order, at revision {}; its Yard Log is closed\n",
            act["revision"]
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout), said);
    }
}

#[test]
fn a_drop_of_an_assembly_that_has_ended_is_refused_saying_how_and_changes_nothing() {
    let gone = started();
    dropped(&gone, &["Not wanted."]);
    let mut merged = started();
    closed(&merged);
    merged_into_base(&mut merged);
    // The drop that meets the merge first records it, and a later one changes nothing.
    let (_, met) = dropped(&merged, &["Not wanted."]);
    says_shipped(&met);
    assert!(assembly(&merged)["merged"].is_object(), "{met}");
    for (yard, how) in [
        (gone, "it is dropped already"),
        (merged, "the Assembly is shipped"),
    ] {
        let before = snapshot(&yard.scratch.0);
        let (output, refused) = dropped(&yard, &["Not wanted."]);
        assert_eq!(output.status.code(), Some(1), "{refused}");
        assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
        let message = refused["errors"][0]["message"].as_str().unwrap();
        assert!(message.contains(how), "{message}");
        assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    }
}

#[test]
fn a_drop_withdraws_every_open_submission_and_keeps_the_reason_the_head_and_the_station() {
    let yard = started();
    let sent = yard.write("s1", ASK_AT_ORDER, &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let (output, closed) = dropped(&yard, &["The shelf is no longer wanted."]);
    assert!(output.status.success(), "{closed}");
    assert_eq!(closed["outcome"], "dropped");
    assert_eq!(closed["dropped"]["station"], "order");
    assert_eq!(closed["dropped"]["head"], STARTED);
    let read = yard.read("s1", &[]);
    assert_eq!(read["submissions"], json!([]), "{read}");
    let assembly = &read["yardLog"]["assembly"];
    assert_eq!(assembly["state"], "dropped");
    assert_eq!(assembly["station"], "order");
    assert_eq!(
        assembly["dropped"]["reason"],
        "The shelf is no longer wanted."
    );
    assert_eq!(assembly["dropped"]["head"], STARTED);
    let last = last_cycle(&read);
    assert_eq!(last["end"]["how"], "dropped", "{last}");
}

#[test]
fn a_drop_of_a_plain_yard_log_or_with_no_reason_is_refused_and_changes_nothing() {
    let plain = Yard::new();
    plain.write("s1", ASK, &[]);
    let before = snapshot(&plain.scratch.0);
    let (output, refused) = dropped(&plain, &["Not wanted."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "plain", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("only an Assembly"), "{message}");
    assert!(snapshot(&plain.scratch.0) == before, "a file changed");
    // Its agents have all gone unheard, which the refused drop leaves for a later command to record.
    let mut yard = started();
    yard.heard(&[("s1", "2026-01-01T00:05:00Z")]);
    yard.clock = Clock::fixed(EPOCH + 5_000);
    let before = snapshot(&yard.scratch.0);
    let (output, refused) = dropped(&yard, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "reason", "{refused}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn a_dropped_assembly_refuses_writes_and_answers_as_closed_yard_log_and_reads_as_dropped_once_merged()
 {
    let mut yard = started();
    yard.write("s1", ASK_AT_ORDER, &["--send"]);
    dropped(&yard, &["Not wanted."]);
    let before = snapshot(&yard.scratch.0);
    let output = yard.run_with(&["write", "--session", "s1"], ASK_AT_ORDER);
    assert_eq!(output.status.code(), Some(1));
    let refused = document("write", &output);
    assert_eq!(refused["errors"][0]["kind"], "closed", "{refused}");
    let answers = r#"[{"block": "q1", "labels": ["Top"]}]"#;
    let output = yard.run_with(&["answer", "--session", "s1"], answers);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(document("answer", &output)["outcome"], "refused");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    merged_into_base(&mut yard);
    assert_eq!(assembly(&yard)["state"], "dropped");
}

#[test]
fn the_closing_of_its_pull_request_is_the_only_record_a_dropped_assembly_takes() {
    let yard = approved_to_ship();
    pr(&yard, "open", &[]);
    dropped(&yard, &["The forge review found it unneeded."]);
    assert_eq!(assembly(&yard)["dropped"]["pullClosed"], false);
    let (output, refused) = pr(&yard, "open", &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(refused["errors"][0]["kind"], "dropped", "{refused}");
    let (output, recorded) = pr(&yard, "closed", &[]);
    assert!(output.status.success(), "{recorded}");
    assert_eq!(recorded["assembly"]["state"], "dropped");
    assert_eq!(assembly(&yard)["dropped"]["pullClosed"], true);
}

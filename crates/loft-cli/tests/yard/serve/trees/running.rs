//! Which of the Yard Logs the page server lists have a running session, by when the sessions that
//! wrote each were last heard, and when the others last had one.

use serde_json::Value;
use software_plant::Clock;

use super::open_page;
use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::yard::{ASK, EPOCH_TEXT, Yard, document};
use crate::yard::assembly::endings::{approved_to_ship, merged_by, read_at};
use crate::yard::assembly::{ASK_AT_ORDER, started};
use crate::yard::serve::logs::stream_until;

/// What the page server lists of `yard`'s only tree, under `kind`: its first Yard Log there.
fn listed(yard: &Yard, kind: &str) -> Value {
    let served = Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let listing = served.get("/api/trees").json();
    let entry = listing["repositories"][0]["trees"][0][kind][0].clone();
    assert!(entry.is_object(), "{listing}");
    entry
}

/// A Yard Log that sessions `s1` and `s2` wrote at [`EPOCH`], the second last heard 30 seconds
/// later, with the clock `seconds` past it.
fn written_by_two(seconds: u64) -> Yard {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    let more = r#"[{"id": "n", "kind": "note", "stage": "shape", "markdown": "More."}]"#;
    let written = yard.write("s2", more, &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard.heard(&[("s1", EPOCH_TEXT), ("s2", "2026-01-01T00:00:30Z")]);
    yard.clock = Clock::fixed(EPOCH + seconds);
    yard
}

#[test]
fn a_yard_log_has_a_running_session_while_one_that_wrote_it_was_heard_in_the_last_60_seconds() {
    let running = listed(&written_by_two(89), "logs");
    assert_eq!(running["running"], true, "{running}");
    assert!(running.get("lastAt").is_none(), "{running}");
    let stopped = listed(&written_by_two(90), "logs");
    assert_eq!(stopped["running"], false, "{stopped}");
    assert_eq!(stopped["lastAt"], "2026-01-01T00:00:30Z", "{stopped}");
}

#[test]
fn a_session_that_writes_a_yard_log_is_heard_by_that_change() {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    yard.clock = Clock::fixed(EPOCH + 59);
    let running = listed(&yard, "logs");
    assert_eq!(running["running"], true, "{running}");
    yard.clock = Clock::fixed(EPOCH + 60);
    let stopped = listed(&yard, "logs");
    assert_eq!(stopped["running"], false, "{stopped}");
    assert_eq!(stopped["lastAt"], EPOCH_TEXT, "{stopped}");
}

#[test]
fn the_list_gives_neither_the_sessions_nor_the_last_change_it_reads_a_running_session_from() {
    for (yard, kind) in [(written_by_two(30), "logs"), (started(), "assemblies")] {
        let listed = listed(&yard, kind);
        for field in ["sessions", "acted"] {
            assert!(listed.get(field).is_none(), "{listed}");
            assert!(listed["assembly"].get(field).is_none(), "{listed}");
        }
    }
}

#[test]
fn a_closed_yard_log_has_no_running_session_and_last_had_one_at_its_close() {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    yard.clock = Clock::fixed(EPOCH + 10);
    document("close", &yard.run(&["close", "--session", "s1"]));
    yard.heard(&[("s1", "2026-01-01T00:00:20Z")]);
    yard.clock = Clock::fixed(EPOCH + 25);
    let listed = listed(&yard, "logs");
    assert_eq!(listed["closed"], true, "{listed}");
    assert_eq!(listed["running"], false, "{listed}");
    assert_eq!(listed["lastAt"], "2026-01-01T00:00:10Z", "{listed}");
}

#[test]
fn a_merged_assembly_last_had_a_session_at_its_merge_however_late_that_was_recorded() {
    let mut yard = approved_to_ship();
    merged_by(&mut yard, "5e5e5e5", EPOCH + 10);
    let read = read_at(&mut yard, 90_000);
    assert_eq!(read["yardLog"]["closed"]["at"], "2026-01-02T01:00:00Z");
    let listed = listed(&yard, "assemblies");
    assert_eq!(listed["assembly"]["state"], "shipped", "{listed}");
    assert_eq!(listed["running"], false, "{listed}");
    assert_eq!(listed["lastAt"], "2026-01-01T00:00:10Z", "{listed}");
}

#[test]
fn an_assembly_closed_before_its_merge_last_had_a_session_at_its_close() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 5);
    document("close", &yard.run(&["close", "--session", "s1"]));
    merged_by(&mut yard, "5e5e5e5", EPOCH + 10);
    read_at(&mut yard, 90_000);
    let listed = listed(&yard, "assemblies");
    assert_eq!(listed["assembly"]["state"], "shipped", "{listed}");
    assert_eq!(listed["lastAt"], "2026-01-01T00:00:05Z", "{listed}");
}

#[test]
fn an_assembly_that_waits_on_the_person_runs_while_its_session_is_heard_and_a_paused_one_does_not()
{
    let mut yard = started();
    yard.write("s1", ASK_AT_ORDER, &["--send"]);
    yard.heard(&[("s1", "2026-01-01T00:00:20Z")]);
    yard.clock = Clock::fixed(EPOCH + 40);
    let waiting = listed(&yard, "assemblies");
    assert_eq!(waiting["assembly"]["state"], "waits on you", "{waiting}");
    assert_eq!(waiting["running"], true, "{waiting}");
    let pause = yard.run(&["assembly", "pause", "--session", "s1"]);
    assert_eq!(pause.status.code(), Some(0), "{pause:?}");
    let paused = listed(&yard, "assemblies");
    assert_eq!(paused["assembly"]["state"], "paused", "{paused}");
    assert_eq!(paused["running"], false, "{paused}");
    assert_eq!(
        paused["lastAt"], "2026-01-01T00:00:40Z",
        "its session is still heard, so the work ended with the pause: {paused}"
    );
}

#[test]
fn a_session_that_starts_reaches_open_pages_within_six_seconds_with_no_change_to_a_yard_log() {
    let mut yard = Yard::new();
    yard.write("s1", ASK, &[]);
    yard.clock = Clock::fixed(EPOCH + 90);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let running = || {
        served.get("/api/trees").json()["repositories"][0]["trees"][0]["logs"][0]["running"].clone()
    };
    assert_eq!(running(), false);
    let mut reader = open_page(&served);
    yard.heard(&[("s1", "2026-01-01T00:01:20Z")]);
    assert!(
        stream_until(&mut reader, "change"),
        "no change within 6 seconds"
    );
    assert_eq!(running(), true);
}

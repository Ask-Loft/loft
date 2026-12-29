//! An interruption of an Assembly at work: once every agent of it has gone unheard for 60
//! seconds, as the page server records each session heard, a read and the page's listing give it
//! as paused by an interruption since the last of them was heard. The next command an agent runs
//! on it records the interruption, with its start, its end and its session, and records it once.

use serde_json::{Value, json};
use software_plant::Clock;

use crate::common::EPOCH;
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::{EPOCH_TEXT, Yard, document};
use crate::yard::assembly::endings::{approved_to_ship, merged_by, pr};
use crate::yard::assembly::{assembly, started};

/// The Assembly as a read gives it to the person, whom no agent calls for.
fn read_by_the_person(yard: &Yard) -> Value {
    document("read", &yard.run(&["read"]))["yardLog"]["assembly"].clone()
}

/// An Assembly started at [`EPOCH`] by session `s1`, last heard then, with the clock `seconds`
/// later.
fn unheard_for(seconds: u64) -> Yard {
    let mut yard = started();
    yard.heard(&[("s1", EPOCH_TEXT)]);
    yard.clock = Clock::fixed(EPOCH + seconds);
    yard
}

#[test]
fn an_assembly_whose_agents_all_went_unheard_for_60_seconds_reads_as_paused_by_an_interruption_since_the_last_was_heard()
 {
    let at_work = read_by_the_person(&unheard_for(59));
    assert_eq!(at_work["state"], "at work", "{at_work}");
    assert!(at_work.get("interrupted").is_none(), "{at_work}");
    let interrupted = read_by_the_person(&unheard_for(60));
    assert_eq!(interrupted["state"], "paused", "{interrupted}");
    assert_eq!(interrupted["interrupted"], EPOCH_TEXT);
    assert_eq!(
        interrupted["pauses"],
        json!([]),
        "a read recorded the interruption"
    );
}

#[test]
fn an_assembly_one_of_whose_agents_was_heard_in_the_last_60_seconds_reads_as_at_work() {
    let mut yard = started();
    let note =
        json!([{"id": "n", "kind": "note", "stage": "order", "title": "N", "markdown": "N."}]);
    let written = yard.write("s2", &note.to_string(), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    yard.heard(&[("s1", EPOCH_TEXT), ("s2", "2026-01-01T00:00:30Z")]);
    yard.clock = Clock::fixed(EPOCH + 89);
    assert_eq!(read_by_the_person(&yard)["state"], "at work");
    yard.clock = Clock::fixed(EPOCH + 90);
    let interrupted = read_by_the_person(&yard);
    assert_eq!(interrupted["state"], "paused", "{interrupted}");
    assert_eq!(interrupted["interrupted"], "2026-01-01T00:00:30Z");
}

#[test]
fn the_next_command_an_agent_runs_records_the_interruption_once_with_its_start_its_end_and_its_session()
 {
    let mut yard = unheard_for(300);
    let read = yard.read("s2", &[]);
    let carried_on = &read["yardLog"]["assembly"];
    assert_eq!(carried_on["state"], "at work", "{carried_on}");
    let pauses = carried_on["pauses"].as_array().unwrap();
    assert_eq!(pauses.len(), 1, "{carried_on}");
    assert_eq!(pauses[0]["cause"], "interruption");
    assert_eq!(pauses[0]["since"], EPOCH_TEXT);
    assert_eq!(pauses[0]["resumed"]["act"]["at"], "2026-01-01T00:05:00Z");
    assert_eq!(
        pauses[0]["resumed"]["act"]["by"]["session"], "s2",
        "{pauses:?}"
    );
    yard.clock = Clock::fixed(EPOCH + 330);
    let again = assembly(&yard);
    assert_eq!(again["state"], "at work", "{again}");
    assert_eq!(again["pauses"].as_array().map(Vec::len), Some(1), "{again}");
}

#[test]
fn a_session_heard_later_on_an_assembly_its_base_branch_holds_records_no_interruption_but_the_one_its_merge_ended()
 {
    // The merge came 30 seconds after the last of the agents was heard, then 200 seconds after.
    for (merged, ended) in [(30, 0), (200, 1)] {
        let mut yard = started();
        merged_by(&mut yard, "2e2e2e2", EPOCH + merged);
        yard.heard(&[("s1", EPOCH_TEXT)]);
        yard.clock = Clock::fixed(EPOCH + 300);
        let shipped = assembly(&yard);
        assert_eq!(shipped["state"], "shipped", "{shipped}");
        assert_eq!(shipped["merged"]["commit"], "2e2e2e2", "{shipped}");
        assert_eq!(shipped["pauses"].as_array().unwrap().len(), ended);
        yard.clock = Clock::fixed(EPOCH + 900);
        let before = snapshot(&yard.scratch.0);
        let later = yard.read("s2", &[]);
        assert_eq!(later["yardLog"]["assembly"]["pauses"], shipped["pauses"]);
        assert!(snapshot(&yard.scratch.0) == before, "a file changed");
    }
}

#[test]
fn a_session_heard_later_on_an_assembly_whose_agent_is_to_record_its_merge_records_no_interruption()
{
    let mut yard = approved_to_ship();
    let (output, opened) = pr(&yard, "open", &[]);
    assert!(output.status.success(), "{opened}");
    merged_by(&mut yard, "2e2e2e2", EPOCH + 200);
    yard.heard(&[("s1", EPOCH_TEXT)]);
    yard.clock = Clock::fixed(EPOCH + 300);
    let before = snapshot(&yard.scratch.0);
    let shipped = assembly(&yard);
    assert_eq!(shipped["state"], "shipped", "{shipped}");
    assert_eq!(shipped["pauses"], json!([]), "{shipped}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn the_page_lists_an_assembly_whose_agents_all_went_unheard_as_paused_by_an_interruption() {
    let yard = unheard_for(60);
    let served = Served::start(&yard, &["--tree", &yard.scratch.0.display().to_string()]);
    let listing = served.get("/api/trees").json();
    let entry = &listing["repositories"][0]["trees"][0]["assemblies"][0]["assembly"];
    assert_eq!(entry["state"], "paused", "{listing}");
    assert_eq!(entry["pausedBy"], "interruption");
    assert_eq!(entry["since"], EPOCH_TEXT);
    assert!(entry.get("sessions").is_none(), "{entry}");
    assert!(entry.get("acted").is_none(), "{entry}");
}

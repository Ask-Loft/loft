//! What a read derives of an Assembly's cycles: each cycle's time paused, waiting on the person
//! and at work, its revisions, its people, and its decisions by who took them.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::figures::{Decided, figures};
use yardlog::record::body::Verdict;
use yardlog::write::back::back;
use yardlog::write::pause::{Hold, pause, resume};
use yardlog::write::ship::pull;

use super::endings::{approved, pull as forge};
use super::{asked, decide, facts, gated, send, started, write};
use crate::common::{answer, at, context, main_agent, person};

/// The person's pause or resume at `seconds`, on the page.
fn held(seconds: u64) -> Hold {
    Hold {
        at: at(seconds),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Page,
        recorder: None,
        reason: None,
    }
}

/// The decision `id` at Intent, taken by `taker`.
fn decision(id: &str, taker: &str) -> Value {
    json!([{"id": id, "kind": "decision", "stage": "order", "title": id,
            "consequence": "So it is.", "takenBy": taker}])
}

/// An Assembly whose Intent took 90 seconds: a decision of the agent's at 5; a question sent at 10
/// and answered at 30 while a pause lasted from 20 to 40; the intent sent at 50, rejected at 60,
/// sent again at 70 and approved at 90; a decision of the person's at 80.
fn ordered() -> YardLog {
    let mut log = started();
    write(
        &mut log,
        &decision("alone", "agent"),
        &context(&main_agent(), 5),
    );
    let question = json!([{"id": "q1", "kind": "question", "stage": "order",
        "prompt": "Which wood?", "header": "Wood", "options": [{"label": "Oak"}, {"label": "Ash"}]}]);
    send(&mut log, &question, 10);
    pause(&mut log, &held(20), &facts(), false).unwrap();
    answer(&mut log, "q1", "Oak", &person(Channel::Page, 30));
    resume(&mut log, &held(40), &facts(), false).unwrap();
    let intent = gated("intent", "order", "intent-agreed", "A shelf.");
    send(&mut log, &json!([intent]), 50);
    decide(&mut log, "intent", Verdict::Rejected, 60, &facts());
    let again = gated("intent", "order", "intent-agreed", "A shelf of oak.");
    send(&mut log, &json!([again]), 70);
    write(
        &mut log,
        &decision("chosen", "person"),
        &context(&main_agent(), 80),
    );
    decide(&mut log, "intent", Verdict::Approved, 90, &facts());
    log
}

#[test]
fn a_cycle_s_time_paused_is_the_time_a_pause_was_open_during_it() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    assert_eq!(cycles[0].cycle.station.as_str(), "order");
    assert_eq!(cycles[0].paused, 20);
}

#[test]
fn a_cycle_s_time_waiting_is_the_time_outside_a_pause_that_a_submission_was_open() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    // The question waited from 10 to 20, the pause holding the rest; the intent from 50 to 60
    // and from 70 to 90.
    assert_eq!(cycles[0].waiting, 10 + 10 + 20);
}

#[test]
fn a_cycle_s_time_waiting_counts_the_time_at_ship_its_open_pull_request_waited_on_the_merge() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    let checks = |state: &str| {
        json!([{"id": "checks", "kind": "task", "stage": "ship",
                "title": "Wait for the checks", "state": state}])
    };
    write(&mut log, &checks("active"), &context(&main_agent(), 20));
    write(&mut log, &checks("done"), &context(&main_agent(), 30));
    pull(&mut log, &forge("closed", 50), &facts()).unwrap();
    pull(&mut log, &forge("open", 80), &facts()).unwrap();
    back(&mut log, &asked("build", "More.", 90), &facts()).unwrap();
    let cycles = figures(&log, at(113), None);
    let (ship, build) = (&cycles[cycles.len() - 2], &cycles[cycles.len() - 1]);
    assert_eq!(ship.cycle.station.as_str(), "ship");
    // It waited from 13 to 20 and from 30 to 50, no task of Ship active, and from 80 to the return.
    assert_eq!(ship.waiting, 7 + 20 + 10);
    assert_eq!(build.cycle.station.as_str(), "build");
    assert_eq!(
        build.waiting, 0,
        "an Assembly away from Ship waits on no merge"
    );
}

#[test]
fn a_cycle_s_time_at_work_is_the_rest_of_its_time() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    assert_eq!(cycles[0].at_work, 90 - 20 - 40);
    assert_eq!(cycles[1].cycle.station.as_str(), "specify");
    assert_eq!(
        (cycles[1].at_work, cycles[1].waiting, cycles[1].paused),
        (60, 0, 0),
        "the open cycle runs until now"
    );
}

#[test]
fn a_pause_across_a_cycle_s_end_counts_toward_each_cycle_for_its_own_part() {
    let mut log = started();
    let intent = gated("intent", "order", "intent-agreed", "A shelf.");
    send(&mut log, &json!([intent]), 10);
    pause(&mut log, &held(40), &facts(), false).unwrap();
    decide(&mut log, "intent", Verdict::Approved, 60, &facts());
    resume(&mut log, &held(90), &facts(), false).unwrap();
    let cycles = figures(&log, at(100), None);
    assert_eq!((cycles[0].paused, cycles[0].waiting), (20, 30));
    assert_eq!((cycles[1].paused, cycles[1].at_work), (30, 10));
}

#[test]
fn an_interruption_the_read_derives_counts_as_paused_until_now() {
    let log = started();
    let cycles = figures(&log, at(100), Some(at(40)));
    assert_eq!((cycles[0].paused, cycles[0].at_work), (60, 40));
}

#[test]
fn a_revision_is_a_version_of_a_gated_block_sent_after_the_person_rejected_the_one_before_it() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    assert_eq!((cycles[0].revisions, cycles[1].revisions), (1, 0));
}

#[test]
fn the_people_of_a_cycle_are_the_persons_its_answers_and_deeds_name() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    assert_eq!(
        cycles[0].people,
        [("Ada".to_owned(), "ada@example.com".to_owned())]
    );
    assert!(cycles[1].people.is_empty(), "{:?}", cycles[1].people);
}

#[test]
fn the_decisions_the_agent_took_alone_are_counted_apart_from_those_a_person_took() {
    let log = ordered();
    let cycles = figures(&log, at(150), None);
    assert_eq!(
        cycles[0].decisions,
        Decided {
            person: 1,
            agent: 1
        }
    );
    assert_eq!(cycles[1].decisions, Decided::default());
}

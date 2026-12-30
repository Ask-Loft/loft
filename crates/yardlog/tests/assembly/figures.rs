//! What a read derives of an Assembly's cycles: each cycle's time paused, waiting on the person
//! and at work, a cycle the merge ended counted to when the Assembly was merged, its revisions,
//! its people, and its decisions by who took them.

use serde_json::{Value, json};
use yardlog::actor::act::Channel;
use yardlog::assembly::figures::{Decided, counted_to, figures, last_change};
use yardlog::assembly::standing::standing;
use yardlog::record::body::Verdict;
use yardlog::write::Facts;
use yardlog::write::pause::{Hold, pause, resume};
use yardlog::write::ship::{pull, seen};
use yardlog::{Actor, YardLog};

use super::endings::{answered_apart, approved, merged_pull};
use super::{decide, facts, gated, send, started, write};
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
fn a_submission_answered_in_part_in_each_of_two_joined_copies_waited_until_the_last_answer() {
    let log = answered_apart();
    let ship = figures(&log, at(1_000), None).pop().unwrap();
    assert_eq!(ship.waiting, 300 - 20);
    assert_eq!(ship.at_work, (20 - 12) + (1_000 - 300), "Ship began at 12");
}

#[test]
fn an_interruption_starts_no_earlier_than_the_last_of_the_answers_given_in_two_joined_copies() {
    let mut log = answered_apart();
    let read = standing(&log, false).unwrap();
    let read = read.heard(&[Some(at(25))], at(1_000));
    assert_eq!(read.interrupted, Some(at(300)));
    let heard = Facts {
        heard: [("session-a".to_owned(), vec![(at(25), None)])].into(),
        ..facts()
    };
    let reader = Actor::Agent(main_agent());
    let merge = ("m1".to_owned(), at(1_000));
    seen(&mut log, merge, (reader, at(2_000)), &heard).unwrap();
    let ship = figures(&log, at(5_000), None).pop().unwrap();
    assert_eq!((ship.waiting, ship.paused), (300 - 20, 1_000 - 300));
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

/// The seconds the Ship cycle of `log`, at work alone, ran: figures read long after the merge.
fn shipping(log: &YardLog) -> (u64, u64) {
    let started = log.assembly().unwrap().current().unwrap().act.at;
    let cycles = figures(log, at(5_000), None);
    let ship = cycles.last().unwrap();
    assert_eq!(ship.cycle.station.as_str(), "ship");
    assert_eq!((ship.waiting, ship.paused), (0, 0));
    let since = started.unix_seconds() - at(0).unix_seconds();
    (since, ship.at_work)
}

#[test]
fn a_cycle_the_merge_ended_runs_to_when_the_assembly_was_merged() {
    let mut forged = approved();
    pull(&mut forged, &merged_pull(21, Some(at(20))), &facts()).unwrap();
    let (started, at_work) = shipping(&forged);
    assert_eq!(at_work, 20 - started);
    let mut based = approved();
    let reader = Actor::Agent(main_agent());
    seen(
        &mut based,
        ("m1".to_owned(), at(30)),
        (reader, at(400)),
        &facts(),
    )
    .unwrap();
    let (started, at_work) = shipping(&based);
    assert_eq!(
        at_work,
        30 - started,
        "a merge seen later runs to its commit's time"
    );
}

#[test]
fn a_cycle_the_merge_ended_with_no_time_of_merge_runs_to_the_act_that_recorded_it() {
    let mut log = approved();
    pull(&mut log, &merged_pull(21, None), &facts()).unwrap();
    let (started, at_work) = shipping(&log);
    assert_eq!(at_work, 21 - started);
}

#[test]
fn a_shipped_assembly_whose_merge_is_not_recorded_counts_to_the_last_change_of_its_yard_log() {
    let mut log = approved();
    let last = last_change(&log);
    let on_base = standing(&log, true).unwrap();
    assert_eq!(counted_to(&log, &on_base, at(5_000)), last);
    assert_eq!(counted_to(&log, &on_base, at(1)), at(1), "never after now");
    let at_work = standing(&log, false).unwrap();
    assert_eq!(counted_to(&log, &at_work, at(5_000)), at(5_000));
    pull(&mut log, &merged_pull(21, None), &facts()).unwrap();
    let merged = standing(&log, true).unwrap();
    assert_eq!(
        counted_to(&log, &merged, at(5_000)),
        at(5_000),
        "a recorded merge ends the cycle itself"
    );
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

//! The interruption a merge ends: where every agent of an Assembly at work had gone unheard by its
//! merge, the record of the merge records that interruption too, so that the time until the merge
//! is paused and not at work. It starts no earlier than the person's last answer, and an Assembly
//! that waited on the person, or that the person paused, was not interrupted.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::figures::{Figures, figures, last_change};
use yardlog::assembly::standing::UNHEARD;
use yardlog::record::assembly::{Cause, Pause};
use yardlog::write::Facts;
use yardlog::write::pause::{Hold, pause};
use yardlog::write::respond::close;
use yardlog::write::ship::{pull, seen};

use super::{approved, merged_pull};
use crate::assembly::{facts, send};
use crate::common::{ada, answer, at, main_agent, person};

/// The facts of a write by when the last of the Assembly's agents was heard at `heard` seconds.
fn heard(heard: u64) -> Facts {
    Facts {
        heard: Some(at(heard)),
        ..facts()
    }
}

/// Records in `log` its merge at `merged` seconds, seen on the base branch by the person at
/// `seconds`, the last of its agents heard at `last`.
fn see(log: &mut YardLog, merged: u64, seconds: u64, last: u64) {
    let merge = ("m1".to_owned(), at(merged));
    seen(log, merge, (ada(), at(seconds)), &heard(last)).unwrap();
}

fn pauses(log: &YardLog) -> &[Pause] {
    &log.assembly().unwrap().pauses
}

/// The figures of the last cycle of `log`, read long after the merge.
fn shipping(log: &YardLog) -> Figures<'_> {
    figures(log, at(90_000), None).pop().unwrap()
}

/// The question an agent asks at Ship.
fn tag() -> serde_json::Value {
    json!([{"id": "q", "kind": "question", "stage": "ship", "prompt": "Tag it?",
        "header": "Tag", "options": [{"label": "Yes"}, {"label": "No"}]}])
}

#[test]
fn a_merge_once_every_agent_went_unheard_records_the_interruption_it_ended() {
    let mut log = approved();
    see(&mut log, 500, 600, 20);
    let merged = log.assembly().unwrap().merged.clone().unwrap();
    let [ended] = pauses(&log) else {
        panic!("one pause: {:?}", pauses(&log));
    };
    assert_eq!(ended.cause, Cause::Interruption);
    assert_eq!(ended.since, Some(at(20)));
    assert_eq!(ended.deed.act, merged.act);
    assert_eq!(ended.head.as_deref(), Some("c1"));
    let resumed = ended.resumed.as_ref().expect("the merge ended it");
    assert_eq!(resumed.deed.act, merged.act);
    let ship = shipping(&log);
    assert_eq!((ship.paused, ship.waiting), (500 - 20, 0));
    assert_eq!(ship.at_work, 20 - 12, "from the start of Ship at 12");
    assert_eq!(
        ship.people,
        [],
        "who recorded the merge did not work in the cycle"
    );
}

#[test]
fn a_merge_before_every_agent_went_unheard_for_60_seconds_records_no_interruption() {
    let unheard = |seconds: u64| {
        let mut log = approved();
        see(&mut log, 20 + seconds, 5_000, 20);
        pauses(&log).len()
    };
    assert_eq!(unheard(UNHEARD - 1), 0);
    assert_eq!(unheard(UNHEARD), 1);
}

#[test]
fn a_merge_where_no_agent_was_heard_on_the_machine_records_no_interruption() {
    let mut log = approved();
    let merge = ("m1".to_owned(), at(500));
    seen(&mut log, merge, (ada(), at(600)), &facts()).unwrap();
    assert_eq!(pauses(&log), []);
}

#[test]
fn an_interruption_a_merge_ends_starts_no_earlier_than_the_person_s_last_answer() {
    let mut log = approved();
    send(&mut log, &tag(), 20);
    answer(&mut log, "q", "Yes", &person(Channel::Page, 300));
    see(&mut log, 1_000, 2_000, 25);
    assert_eq!(pauses(&log)[0].since, Some(at(300)));
    let ship = shipping(&log);
    assert_eq!((ship.waiting, ship.paused), (300 - 20, 1_000 - 300));
    assert_eq!(ship.at_work, 20 - 12);
}

#[test]
fn a_merge_while_the_assembly_waits_on_the_person_or_is_paused_records_no_interruption() {
    let mut waiting = approved();
    send(&mut waiting, &tag(), 20);
    see(&mut waiting, 1_000, 2_000, 25);
    assert_eq!(pauses(&waiting), []);
    let ship = shipping(&waiting);
    assert_eq!((ship.at_work, ship.waiting), (20 - 12, 1_000 - 20));
    let mut paused = approved();
    let lunch = Hold {
        at: at(30),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Page,
        recorder: None,
        reason: None,
    };
    pause(&mut paused, &lunch, &facts(), false).unwrap();
    see(&mut paused, 1_000, 2_000, 25);
    let causes: Vec<Cause> = pauses(&paused).iter().map(|pause| pause.cause).collect();
    assert_eq!(causes, [Cause::Person]);
}

#[test]
fn a_fast_forward_dated_by_the_last_change_ends_no_interruption() {
    let mut log = approved();
    send(&mut log, &tag(), 20);
    answer(&mut log, "q", "Yes", &person(Channel::Page, 300));
    let last = last_change(&log);
    assert_eq!(last, at(300));
    see(&mut log, 300, 2_000, 25);
    assert_eq!(pauses(&log), []);
}

#[test]
fn a_merge_after_the_agent_closed_yard_log_ends_the_interruption_since_the_close() {
    let mut log = approved();
    close(&mut log, main_agent(), at(40)).unwrap();
    see(&mut log, 1_000, 2_000, 25);
    assert_eq!(pauses(&log)[0].since, Some(at(40)));
    assert_eq!(shipping(&log).at_work, 40 - 12);
}

#[test]
fn a_pull_request_recorded_as_merged_records_the_interruption_its_merge_ended_and_only_once() {
    let mut log = approved();
    pull(&mut log, &merged_pull(600, Some(at(500))), &heard(20)).unwrap();
    assert_eq!(pauses(&log)[0].since, Some(at(20)));
    assert_eq!(shipping(&log).at_work, 20 - 12);
    let mut replaced = approved();
    see(&mut replaced, 500, 600, 20);
    let replacing = merged_pull(700, Some(at(450)));
    pull(&mut replaced, &replacing, &heard(20)).unwrap();
    assert_eq!(pauses(&replaced).len(), 1);
    assert_eq!(shipping(&replaced).paused, 450 - 20);
}

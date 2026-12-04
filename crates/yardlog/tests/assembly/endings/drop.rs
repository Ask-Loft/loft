//! Dropping an Assembly: the drop closes Yard Log as any close does, records the person's reason
//! and the branch's head and ends the cycle as dropped; it is final, refused for a plain Yard Log
//! or with no reason, never reads as shipped, and the closing of its pull request is the only
//! record it takes afterwards.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::standing::{State, standing};
use yardlog::log::Given;
use yardlog::query;
use yardlog::record::assembly::Ending;
use yardlog::record::line::StationId;
use yardlog::write::Refusal;
use yardlog::write::respond::{self, Refused, Reply};
use yardlog::write::ship::{Undropped, Unshipped, drop, pull};

use super::{approved, pull as forge};
use crate::assembly::cycles::planned;
use crate::assembly::{facts, send, try_write};
use crate::common::{at, context, handle, main_agent, person, planned as plain};

/// Drops `log` for the main agent at `seconds`, with `reason`.
fn dropped(log: &mut YardLog, reason: &str, seconds: u64) -> Result<u64, Undropped> {
    drop(log, reason, (main_agent(), at(seconds)), &facts())
}

#[test]
fn a_drop_closes_yard_log_withdrawing_its_submissions_and_keeps_the_reason_the_head_and_station() {
    let mut log = planned();
    let question = json!([{"id": "q", "kind": "question", "stage": "build", "prompt": "Which?",
                           "header": "Pick", "options": [{"label": "A"}, {"label": "B"}]}]);
    send(&mut log, &question, 8);
    dropped(&mut log, "The shelf is not needed.", 9).unwrap();
    assert!(log.is_closed());
    let submission = &log.root.submissions[log.root.submissions.len() - 1];
    assert_eq!(query::state_of(&log, submission), query::State::Withdrawn);
    let assembly = log.assembly().unwrap();
    let drop = assembly.dropped.as_ref().unwrap();
    assert_eq!(drop.reason, "The shelf is not needed.");
    assert_eq!(drop.head.as_deref(), Some("c1"));
    assert_eq!(Some(&drop.act), log.root.closed.as_ref());
    let current = assembly.current().unwrap();
    assert_eq!(current.end.as_ref().unwrap().how, Ending::Dropped);
    let standing = standing(&log, false).unwrap();
    assert_eq!(standing.state, State::Dropped);
    assert_eq!(standing.station.map(StationId::as_str), Some("build"));
}

#[test]
fn a_drop_of_a_plain_yard_log_or_with_no_reason_is_refused_and_nothing_changes() {
    let mut log = plain();
    let before = log.clone();
    assert_eq!(dropped(&mut log, "Not needed.", 9), Err(Undropped::Plain));
    assert_eq!(log, before);
    let mut log = planned();
    let before = log.clone();
    assert_eq!(dropped(&mut log, "  ", 9), Err(Undropped::NoReason));
    assert_eq!(log, before);
}

#[test]
fn writes_and_answers_to_a_dropped_assembly_are_refused_as_for_closed_yard_log() {
    let mut log = planned();
    let question = json!([{"id": "q", "kind": "question", "stage": "build", "prompt": "Which?",
                           "header": "Pick", "options": [{"label": "A"}, {"label": "B"}]}]);
    send(&mut log, &question, 8);
    dropped(&mut log, "Not needed.", 9).unwrap();
    let before = log.clone();
    let note = json!([{"id": "n", "kind": "note", "stage": "build", "markdown": "More."}]);
    let refused = try_write(&mut log, &note, &context(&main_agent(), 10));
    assert!(matches!(refused, Err(Refusal::Closed)), "{refused:?}");
    let reply = Reply {
        block: log.find(&handle("q")).unwrap().key,
        given: Given::Answer {
            chosen: vec!["A".to_owned()],
            words: None,
            notes: None,
        },
    };
    let refused = respond::answer(&mut log, &[reply], &person(Channel::Page, 11));
    assert_eq!(refused.err(), Some(Refused::Closed));
    assert_eq!(log, before);
    assert_eq!(standing(&log, true).unwrap().state, State::Dropped);
}

#[test]
fn the_closing_of_its_pull_request_is_the_only_record_a_dropped_assembly_takes() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    dropped(&mut log, "Not needed.", 14).unwrap();
    let before = log.clone();
    for state in ["open", "merged"] {
        let refused = pull(&mut log, &forge(state, 15), &facts());
        assert_eq!(refused, Err(Unshipped::Dropped), "{state}");
        assert_eq!(log, before);
    }
    pull(&mut log, &forge("closed", 16), &facts()).unwrap();
    let pulls = &log.assembly().unwrap().pulls;
    assert_eq!(pulls.last().unwrap().state, "closed");
    assert_eq!(standing(&log, true).unwrap().state, State::Dropped);
}

//! Dropping an Assembly: the drop closes Yard Log as any close does, or keeps the close of an agent
//! that closed it before, records the person's reason and the branch's head and ends the cycle as
//! dropped; it is final, refused for a plain Yard Log, with no reason or once the Assembly has
//! ended, never reads as shipped, and the closing of its pull request is the only record it takes
//! afterwards.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::standing::{State, standing};
use yardlog::log::Given;
use yardlog::query;
use yardlog::record::assembly::Ending;
use yardlog::record::line::StationId;
use yardlog::write::Refusal;
use yardlog::write::respond::{self, Refused, Reply, close};
use yardlog::write::ship::{Undropped, Unshipped, drop, pull};

use super::{approved, merged_pull, pull as forge};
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
fn an_assembly_whose_agent_closed_yard_log_is_dropped_ending_its_cycle_and_keeping_the_close() {
    let recorded = |states: &[&str]| {
        let mut log = approved();
        for state in states {
            pull(&mut log, &forge(state, 13), &facts()).unwrap();
        }
        log
    };
    for (mut log, station, closed_at) in [
        (planned(), "build", "before the ship request was approved"),
        (approved(), "ship", "with no pull request"),
        (recorded(&["open"]), "ship", "with its pull request open"),
        (recorded(&["open", "closed"]), "ship", "with it closed"),
    ] {
        close(&mut log, main_agent(), at(25)).unwrap();
        let closing = log.root.closed.clone();
        let revision = dropped(&mut log, "The forge closed it.", 40).unwrap();
        assert_eq!(revision, log.root.revision, "{closed_at}");
        assert_eq!(log.root.closed, closing, "{closed_at}: the close is kept");
        let assembly = log.assembly().unwrap();
        let drop = assembly.dropped.as_ref().unwrap();
        assert_eq!((drop.act.at, drop.act.revision), (at(40), revision));
        assert_eq!(drop.reason, "The forge closed it.");
        assert_eq!(drop.head.as_deref(), Some("c1"));
        let end = assembly.current().unwrap().end.as_ref().unwrap();
        assert_eq!((&end.how, &end.act), (&Ending::Dropped, &drop.act));
        let standing = standing(&log, false).unwrap();
        assert_eq!(standing.state, State::Dropped, "{closed_at}");
        assert_eq!(standing.station.map(StationId::as_str), Some(station));
    }
}

#[test]
fn a_drop_of_a_shipped_or_dropped_assembly_is_refused_saying_which_and_nothing_changes() {
    let mut shipped = approved();
    pull(&mut shipped, &merged_pull(13, None), &facts()).unwrap();
    let mut gone = approved();
    dropped(&mut gone, "Not needed.", 14).unwrap();
    for (mut log, state, said) in [
        (shipped, State::Shipped, "shipped"),
        (gone, State::Dropped, "dropped"),
    ] {
        let before = log.clone();
        let refused = dropped(&mut log, "Not needed.", 40).unwrap_err();
        assert_eq!(refused, Undropped::Ended(state));
        assert!(refused.to_string().contains(said), "{refused}");
        assert_eq!(log, before, "{said}");
    }
}

#[test]
fn a_drop_of_a_plain_yard_log_or_with_no_reason_is_refused_and_nothing_changes() {
    let mut log = plain();
    let before = log.clone();
    assert_eq!(dropped(&mut log, "Not needed.", 9), Err(Undropped::Plain));
    assert_eq!(log, before);
    let mut closed = planned();
    close(&mut closed, main_agent(), at(8)).unwrap();
    for mut log in [planned(), closed] {
        let before = log.clone();
        assert_eq!(dropped(&mut log, "  ", 9), Err(Undropped::NoReason));
        assert_eq!(log, before);
    }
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
    let mut open = approved();
    pull(&mut open, &forge("open", 13), &facts()).unwrap();
    let mut agent_closed = open.clone();
    close(&mut agent_closed, main_agent(), at(13)).unwrap();
    for mut log in [open, agent_closed] {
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
}

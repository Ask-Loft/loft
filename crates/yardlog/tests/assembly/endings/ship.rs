//! Shipping an Assembly: the agent records the pull request of the approved ship request, each
//! record kept; a merged one records the merge, ends the cycle as merged and closes Yard Log, or
//! keeps the close of an agent that closed Yard Log before the merge; a shipped Assembly is at no
//! station, takes no more records but its publish, and an Assembly the base branch holds reads as
//! shipped unless it is dropped.

use serde_json::json;
use yardlog::assembly::gates::{GateState, state};
use yardlog::assembly::standing::{State, standing};
use yardlog::record::assembly::Ending;
use yardlog::record::line::{GateId, StationGate, StationId};
use yardlog::write::Refusal;
use yardlog::write::back::back;
use yardlog::write::respond::close;
use yardlog::write::ship::{
    MergeSource, Pull, PullState, Unshipped, closed_by_seen_merge, pull, source, takes_the_merge,
};
use yardlog::{Actor, YardLog};

use super::{approved, merged_pull, pull as forge};
use crate::assembly::cycles::planned;
use crate::assembly::{asked, facts, try_write};
use crate::common::{at, context, handle, main_agent};

#[test]
fn a_pull_request_is_kept_with_the_ship_request_and_a_later_record_keeps_the_earlier_states() {
    let mut log = approved();
    let request = log.find(&handle("ship-request")).unwrap().key;
    let (first, _) = pull(&mut log, &forge("open", 13), &facts()).unwrap();
    let (second, revision) = pull(&mut log, &forge("closed", 14), &facts()).unwrap();
    assert_eq!(revision, log.root.revision);
    let pulls = &log.assembly().unwrap().pulls;
    let kept: Vec<_> = (pulls.iter())
        .map(|pull| (pull.key, pull.request, pull.number, pull.state.as_str()))
        .collect();
    assert_eq!(
        kept,
        [(first, request, 7, "open"), (second, request, 7, "closed")]
    );
    assert_eq!(pulls[1].url, "https://forge.example/shelf/pull/7");
    assert_eq!(pulls[1].commit.as_deref(), Some("p14"));
    assert_eq!(pulls[1].act.actor, Actor::Agent(main_agent()));
}

#[test]
fn a_pull_request_recorded_before_the_ship_request_is_approved_is_refused_and_nothing_changes() {
    let mut log = planned();
    let before = log.clone();
    let refused = pull(&mut log, &forge("open", 13), &facts());
    assert_eq!(refused, Err(Unshipped::Unapproved));
    assert_eq!(log, before);
}

/// An Assembly at Ship whose pull request is recorded in `state`, sent back to Build since.
fn sent_back(state: &str) -> YardLog {
    let mut log = approved();
    pull(&mut log, &forge(state, 13), &facts()).unwrap();
    back(&mut log, &asked("build", "A gap.", 14), &facts()).unwrap();
    log
}

#[test]
fn an_open_pull_request_s_end_is_taken_once_the_assembly_was_sent_back_with_its_ship_request() {
    let mut closed = sent_back("open");
    let request = closed.find(&handle("ship-request")).unwrap().key;
    pull(&mut closed, &forge("closed", 20), &facts()).unwrap();
    let assembly = closed.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    assert!(!closed.is_closed());
    assert_eq!(assembly.current().unwrap().station.as_str(), "build");

    let mut shipped = sent_back("open");
    let request = shipped.find(&handle("ship-request")).unwrap().key;
    pull(&mut shipped, &merged_pull(21, Some(at(20))), &facts()).unwrap();
    let assembly = shipped.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    assert_eq!(assembly.merged.as_ref().unwrap().commit, "m1");
    let last = assembly.current().unwrap();
    assert_eq!(last.station.as_str(), "build");
    assert_eq!(last.end.as_ref().unwrap().how, Ending::Merged);
    assert_eq!(standing(&shipped, false).unwrap().state, State::Shipped);
}

#[test]
fn a_sent_back_assembly_takes_no_pull_request_but_the_end_of_the_one_recorded_as_open() {
    let another = Pull {
        number: 8,
        ..merged_pull(20, None)
    };
    let closed = merged_pull(20, None);
    for (state, given) in [
        ("open", forge("open", 20)),
        ("open", another),
        ("closed", closed),
    ] {
        let mut log = sent_back(state);
        let before = log.clone();
        let refused = pull(&mut log, &given, &facts());
        assert_eq!(refused, Err(Unshipped::Unapproved), "{given:?}");
        assert_eq!(log, before);
    }
}

#[test]
fn a_merged_pull_request_records_the_merge_ends_the_cycle_as_merged_and_closes_yard_log() {
    let mut log = approved();
    let before = log.clone();
    assert_eq!(
        pull(&mut log, &forge("merged", 13), &facts()),
        Err(Unshipped::NoMergeCommit)
    );
    assert_eq!(log, before);
    pull(&mut log, &merged_pull(21, Some(at(20))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    let merge = assembly.merged.as_ref().unwrap();
    assert_eq!((merge.commit.as_str(), merge.at), ("m1", Some(at(20))));
    assert_eq!(merge.act.actor, Actor::Agent(main_agent()));
    assert!(log.is_closed());
    let current = assembly.current().unwrap();
    assert_eq!(current.end.as_ref().unwrap().how, Ending::Merged);
    let standing = standing(&log, false).unwrap();
    assert_eq!(standing.state, State::Shipped);
    assert_eq!(standing.station, None);
    let gates = (assembly.line.stations.iter()).filter_map(|station| match &station.gate {
        Some(StationGate::Ends(gate) | StationGate::Opens(gate)) => Some(gate),
        None => None,
    });
    for gate in gates {
        assert_eq!(state(&log, gate), GateState::Passed, "{gate}");
    }
}

#[test]
fn a_pull_request_recorded_as_merged_in_yard_log_its_agent_closed_ships_it_keeping_the_close() {
    let recorded = |state: &str| {
        let mut log = approved();
        pull(&mut log, &forge(state, 13), &facts()).unwrap();
        log
    };
    for (mut log, recorded_before) in [
        (recorded("open"), "an open pull request"),
        (recorded("closed"), "a closed pull request"),
        (approved(), "none"),
    ] {
        assert!(
            !takes_the_merge(&log),
            "{recorded_before}: Yard Log is open"
        );
        close(&mut log, main_agent(), at(25)).unwrap();
        assert!(takes_the_merge(&log), "{recorded_before}");
        let closing = log.root.closed.clone();
        let (key, revision) = pull(&mut log, &merged_pull(30, Some(at(28))), &facts())
            .unwrap_or_else(|refused| panic!("{recorded_before}: {refused}"));
        assert_eq!(revision, log.root.revision);
        let assembly = log.assembly().unwrap();
        assert_eq!(assembly.pulls.last().unwrap().key, key);
        let merge = assembly.merged.as_ref().unwrap();
        assert_eq!((merge.commit.as_str(), merge.at), ("m1", Some(at(28))));
        let end = assembly.current().unwrap().end.as_ref().unwrap();
        assert_eq!(end.how, Ending::Merged, "{recorded_before}");
        assert_eq!(source(assembly), MergeSource::Forge);
        assert_eq!(log.root.closed, closing, "the agent's close is kept");
        assert!(!closed_by_seen_merge(&log));
        assert_eq!(standing(&log, false).unwrap().state, State::Shipped);
        assert!(!takes_the_merge(&log), "{recorded_before}: shipped");
    }
}

#[test]
fn a_pull_request_in_any_state_recorded_in_yard_log_closed_while_ship_approval_had_not_passed_is_refused_and_nothing_changes()
 {
    let sent_back = || {
        let mut log = approved();
        back(
            &mut log,
            &asked("build", "The tests miss a case.", 20),
            &facts(),
        )
        .unwrap();
        log
    };
    for (mut log, closed) in [
        (planned(), "never approved"),
        (sent_back(), "approved, then sent back"),
    ] {
        close(&mut log, main_agent(), at(25)).unwrap();
        assert!(!takes_the_merge(&log), "{closed}");
        let before = log.clone();
        for recorded in [
            forge("open", 30),
            forge("closed", 30),
            merged_pull(30, Some(at(28))),
        ] {
            let state = recorded.state.as_str();
            let refused = pull(&mut log, &recorded, &facts());
            assert_eq!(
                refused,
                Err(Unshipped::ClosedUnapproved),
                "{closed}: {state}"
            );
            assert_eq!(log, before, "{closed}: {state}");
        }
    }
    let said = Unshipped::ClosedUnapproved.to_string();
    assert!(
        said.contains("the gate `ship-approved` had not passed"),
        "{said}"
    );
    assert!(said.contains("takes no pull request"), "{said}");
    assert!(said.contains("not even the record of the merge"), "{said}");
    assert!(!said.contains("once it is merged"), "{said}");
}

#[test]
fn a_pull_request_recorded_open_or_closed_in_yard_log_its_agent_closed_is_refused_and_nothing_changes()
 {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    close(&mut log, main_agent(), at(25)).unwrap();
    let before = log.clone();
    for state in ["open", "closed"] {
        let refused = pull(&mut log, &forge(state, 30), &facts());
        assert_eq!(refused, Err(Unshipped::Closed), "{state}");
        assert_eq!(log, before, "{state}");
    }
    let said = Unshipped::Closed.to_string();
    assert!(said.contains("Yard Log is closed"), "{said}");
    assert!(
        said.contains("takes the record of the merge alone"),
        "{said}"
    );
}

#[test]
fn yard_log_closed_after_a_send_back_takes_the_merge_of_the_pull_request_recorded_as_open_alone() {
    let mut log = sent_back("open");
    let request = log.find(&handle("ship-request")).unwrap().key;
    close(&mut log, main_agent(), at(25)).unwrap();
    assert!(takes_the_merge(&log));
    let another = Pull {
        number: 8,
        ..merged_pull(30, None)
    };
    let before = log.clone();
    for (given, refused) in [
        (forge("open", 30), Unshipped::Closed),
        (forge("closed", 30), Unshipped::Closed),
        (another, Unshipped::ClosedUnapproved),
    ] {
        assert_eq!(
            pull(&mut log, &given, &facts()),
            Err(refused),
            "{}",
            given.state.as_str()
        );
        assert_eq!(log, before);
    }
    pull(&mut log, &merged_pull(30, Some(at(28))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    assert_eq!(assembly.merged.as_ref().unwrap().commit, "m1");
    assert_eq!(log.root.closed, before.root.closed, "the close is kept");
    assert_eq!(standing(&log, false).unwrap().state, State::Shipped);
    assert!(!takes_the_merge(&log));
}

#[test]
fn a_pull_request_s_state_is_open_closed_or_merged_in_any_case_and_kept_in_lowercase() {
    for (given, read) in [
        ("OPEN", Some(PullState::Open)),
        ("Closed", Some(PullState::Closed)),
        ("MERGED", Some(PullState::Merged)),
        ("draft", None),
        ("", None),
    ] {
        assert_eq!(PullState::given(given), read, "{given}");
    }
    let mut log = approved();
    pull(&mut log, &forge("OPEN", 13), &facts()).unwrap();
    let merged = Pull {
        merge: Some(("m1".to_owned(), None)),
        ..forge("MERGED", 14)
    };
    pull(&mut log, &merged, &facts()).unwrap();
    let pulls = &log.assembly().unwrap().pulls;
    let states: Vec<_> = pulls.iter().map(|pull| pull.state.as_str()).collect();
    assert_eq!(states, ["open", "merged"]);
    assert!(log.is_closed(), "a pull request merged in capitals ships");
}

#[test]
fn a_pull_request_is_refused_without_its_address_its_number_or_the_commit_its_state_needs() {
    let mut log = approved();
    let before = log.clone();
    let blank = || Some("  ".to_owned());
    let merge = |commit: &str| Some((commit.to_owned(), None));
    for (given, refused) in [
        (
            Pull {
                url: " ".to_owned(),
                ..forge("open", 13)
            },
            Unshipped::NoAddress,
        ),
        (
            Pull {
                number: 0,
                ..forge("closed", 13)
            },
            Unshipped::NoNumber,
        ),
        (
            Pull {
                commit: None,
                ..forge("open", 13)
            },
            Unshipped::NoCommit,
        ),
        (
            Pull {
                commit: blank(),
                ..forge("open", 13)
            },
            Unshipped::NoCommit,
        ),
        (
            Pull {
                merge: merge(" "),
                ..forge("merged", 13)
            },
            Unshipped::NoMergeCommit,
        ),
    ] {
        assert_eq!(pull(&mut log, &given, &facts()), Err(refused));
        assert_eq!(log, before);
    }
    let closed = Pull {
        commit: None,
        ..forge("closed", 13)
    };
    pull(&mut log, &closed, &facts()).unwrap();
}

#[test]
fn a_shipped_assembly_takes_no_further_pull_request_nor_batch() {
    let mut log = approved();
    pull(&mut log, &merged_pull(13, None), &facts()).unwrap();
    let before = log.clone();
    assert_eq!(
        pull(&mut log, &forge("open", 14), &facts()),
        Err(Unshipped::Shipped)
    );
    let note = json!([{"id": "n", "kind": "note", "stage": "ship", "markdown": "More."}]);
    let refused = try_write(&mut log, &note, &context(&main_agent(), 15));
    assert!(matches!(refused, Err(Refusal::Closed)), "{refused:?}");
    assert_eq!(log, before);
}

#[test]
fn an_assembly_the_base_branch_holds_reads_as_shipped_and_one_it_does_not_stays_at_its_station() {
    let mut log = approved();
    pull(&mut log, &forge("closed", 13), &facts()).unwrap();
    let away = standing(&log, false).unwrap();
    assert_eq!(away.state, State::AtWork);
    assert_eq!(away.station.map(StationId::as_str), Some("ship"));
    let on_base = standing(&log, true).unwrap();
    assert_eq!(on_base.state, State::Shipped);
    assert_eq!(on_base.station, None);
    let ship = GateId::parse("ship-approved").unwrap();
    assert_eq!(state(&log, &ship), GateState::Passed);
}

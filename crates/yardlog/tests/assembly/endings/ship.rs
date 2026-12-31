//! Shipping an Assembly: the agent records the pull request of the approved ship request, each
//! record kept; a merged one records the merge, ends the cycle as merged and closes Yard Log, or
//! keeps the close of an agent that closed Yard Log before the merge; a shipped Assembly is at no
//! station, takes no more records but its publish, and an Assembly the base branch holds reads as
//! shipped unless it is dropped.

use serde_json::json;
use yardlog::Actor;
use yardlog::assembly::gates::{GateState, state};
use yardlog::assembly::standing::{State, standing};
use yardlog::record::assembly::Ending;
use yardlog::record::body::Verdict;
use yardlog::record::line::{GateId, StationGate, StationId};
use yardlog::write::Refusal;
use yardlog::write::back::back;
use yardlog::write::respond::close;
use yardlog::write::ship::{
    MergeSource, Pull, PullState, Unshipped, closed_by_seen_merge, pull, source, waits_for_merge,
};

use super::{approved, merged_pull, pull as forge, recorded, refuses, sent_back};
use crate::assembly::cycles::planned;
use crate::assembly::{asked, decide, facts, gated, move_to, prove, send, try_write};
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
        refuses(&sent_back(state), [given], &Unshipped::Unapproved);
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
    for (mut log, recorded_before) in [
        (recorded(&["open"]), "an open pull request"),
        (recorded(&["closed"]), "a closed pull request"),
        (approved(), "none"),
    ] {
        close(&mut log, main_agent(), at(25)).unwrap();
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
        assert!(!waits_for_merge(&log), "{recorded_before}: shipped");
    }
}

#[test]
fn closed_yard_log_waits_for_a_merge_until_its_pull_request_is_recorded_as_closed() {
    // A ship request approved after the pull request of the one before it was closed, whether sent
    // as a new block or as the same one, waits for another.
    let approved_again = |id| {
        let mut log = recorded(&["open", "closed"]);
        back(&mut log, &asked("qa", "A gap.", 14), &facts()).unwrap();
        move_to(&mut log, "ship", "qa", 15);
        prove(&mut log, "proof-again", 15);
        let request = json!([gated(id, "ship", "ship-approved", "Ready.")]);
        send(&mut log, &request, 16);
        decide(&mut log, id, Verdict::Approved, 17, &facts());
        log
    };
    let served_again = || {
        let mut log = approved_again("ship-request");
        for state in ["open", "closed"] {
            pull(&mut log, &forge(state, 18), &facts()).unwrap();
        }
        log
    };
    // Another pull request is still open though the last one recorded is closed.
    let another_open = || {
        let mut log = recorded(&["open"]);
        for state in ["open", "closed"] {
            let another = Pull {
                number: 8,
                ..forge(state, 14)
            };
            pull(&mut log, &another, &facts()).unwrap();
        }
        log
    };
    for (mut log, waits, of) in [
        (approved(), true, "no pull request yet"),
        (recorded(&["open"]), true, "an open pull request"),
        (recorded(&["open", "closed"]), false, "a closed one"),
        (another_open(), true, "a closed one beside an open one"),
        (approved_again("again"), true, "a closed one, then another"),
        (approved_again("ship-request"), true, "one approved again"),
        (served_again(), false, "one approved again, its own closed"),
        (planned(), false, "no approved ship request"),
    ] {
        assert!(!waits_for_merge(&log), "{of}: Yard Log is open");
        close(&mut log, main_agent(), at(25)).unwrap();
        assert_eq!(waits_for_merge(&log), waits, "{of}");
    }
}

#[test]
fn a_pull_request_in_any_state_recorded_in_yard_log_closed_while_ship_approval_had_not_passed_is_refused_and_nothing_changes()
 {
    let with_no_pull_request = || {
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
        (with_no_pull_request(), "approved, then sent back"),
    ] {
        close(&mut log, main_agent(), at(25)).unwrap();
        assert!(!waits_for_merge(&log), "{closed}");
        let given = merged_pull(30, Some(at(28)));
        let recorded = [forge("open", 30), forge("closed", 30), given];
        refuses(&log, recorded, &Unshipped::ClosedUnapproved);
    }
    let said = Unshipped::ClosedUnapproved.to_string();
    assert!(
        said.contains("the gate `ship-approved` had not passed"),
        "{said}"
    );
    let taken = "takes no pull request but one it holds already";
    assert!(said.contains(taken), "{said}");
    assert!(said.contains("not even the record of the merge"), "{said}");
    assert!(!said.contains("once it is merged"), "{said}");
}

#[test]
fn yard_log_its_agent_closed_refuses_an_open_pull_request_and_the_closing_of_one_not_open() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    close(&mut log, main_agent(), at(25)).unwrap();
    let another = Pull {
        number: 8,
        ..forge("closed", 30)
    };
    refuses(&log, [forge("open", 30), another], &Unshipped::Closed);
    let said = Unshipped::Closed.to_string();
    assert!(said.contains("Yard Log is closed"), "{said}");
    let taken = "takes only the record of the merge or the closing of a pull request recorded as \
                 `open`";
    assert!(said.contains(taken), "{said}");
}

#[test]
fn an_open_pull_request_is_recorded_as_closed_once_in_yard_log_its_agent_closed_keeping_the_close()
{
    let mut log = approved();
    let (_, opened) = pull(&mut log, &forge("open", 13), &facts()).unwrap();
    close(&mut log, main_agent(), at(25)).unwrap();
    let before = log.clone();
    let (key, revision) = pull(&mut log, &forge("closed", 30), &facts()).unwrap();
    assert_eq!(revision, log.root.revision);
    assert!(opened < revision);
    let (assembly, held) = (log.assembly().unwrap(), before.assembly().unwrap());
    let last = assembly.pulls.last().unwrap();
    assert_eq!((last.key, last.state.as_str()), (key, "closed"));
    assert_eq!(assembly.cycles, held.cycles, "the cycle goes on");
    assert_eq!(log.root.closed, before.root.closed, "the close is kept");
    let standing = standing(&log, false).unwrap();
    assert_eq!(standing.station.map(StationId::as_str), Some("ship"));
    let recorded = [forge("open", 40), forge("closed", 40)];
    refuses(&log, recorded, &Unshipped::Closed);
    // The forge can still merge one that was opened again.
    pull(&mut log, &merged_pull(50, None), &facts()).unwrap();
    assert!(log.assembly().unwrap().merged.is_some());
}

#[test]
fn yard_log_closed_after_a_send_back_takes_the_end_of_the_pull_request_recorded_as_open_alone() {
    let mut log = sent_back("open");
    let request = log.find(&handle("ship-request")).unwrap().key;
    close(&mut log, main_agent(), at(25)).unwrap();
    assert!(waits_for_merge(&log));
    let another = Pull {
        number: 8,
        ..merged_pull(30, None)
    };
    refuses(&log, [forge("open", 30)], &Unshipped::Closed);
    refuses(&log, [another], &Unshipped::ClosedUnapproved);
    let closed = log.root.closed.clone();
    let mut ended = log.clone();
    pull(&mut ended, &forge("closed", 30), &facts()).unwrap();
    let last = ended.assembly().unwrap().pulls.last().unwrap();
    assert_eq!((last.request, last.state.as_str()), (request, "closed"));
    assert_eq!(ended.root.closed, closed, "the close is kept");
    assert!(!waits_for_merge(&ended));
    pull(&mut log, &merged_pull(30, Some(at(28))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    assert_eq!(assembly.merged.as_ref().unwrap().commit, "m1");
    assert_eq!(log.root.closed, closed, "the close is kept");
    assert_eq!(standing(&log, false).unwrap().state, State::Shipped);
    assert!(!waits_for_merge(&log));
}

#[test]
fn closed_yard_log_of_a_sent_back_assembly_takes_the_merge_of_a_pull_request_recorded_as_closed() {
    let mut log = sent_back("open");
    let request = log.find(&handle("ship-request")).unwrap().key;
    close(&mut log, main_agent(), at(25)).unwrap();
    let closing = log.root.closed.clone();
    pull(&mut log, &forge("closed", 30), &facts()).unwrap();
    let again = [forge("open", 40), forge("closed", 40)];
    refuses(&log, again, &Unshipped::Closed);
    let another = Pull {
        number: 8,
        ..merged_pull(40, None)
    };
    refuses(&log, [another], &Unshipped::ClosedUnapproved);
    pull(&mut log, &merged_pull(40, Some(at(38))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    assert_eq!(assembly.merged.as_ref().unwrap().commit, "m1");
    assert_eq!(log.root.closed, closing, "the close is kept");
    assert_eq!(standing(&log, false).unwrap().state, State::Shipped);
}

#[test]
fn a_pull_request_recorded_after_the_merge_of_a_sent_back_assembly_is_refused_as_a_shipped_one_s() {
    let mut log = sent_back("open");
    pull(&mut log, &merged_pull(20, Some(at(18))), &facts()).unwrap();
    let again = merged_pull(30, Some(at(18)));
    let another = Pull {
        number: 8,
        ..forge("closed", 30)
    };
    let recorded = [again, forge("open", 30), forge("closed", 30), another];
    refuses(&log, recorded, &Unshipped::Shipped);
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

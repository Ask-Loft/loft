//! Shipping an Assembly: the agent records the pull request of the approved ship request, each
//! record kept; a merged one records the merge, ends the cycle as merged and closes Yard Log; a
//! shipped Assembly is at no station, takes no more records but its publish, and an Assembly the
//! base branch holds reads as shipped unless it is dropped. A merge is recorded at any station once
//! the person approved a ship request in any cycle, with the station it found the Assembly at. The
//! write that ships closes each stage and task still open.

use serde_json::json;
use yardlog::assembly::gates::{GateState, state};
use yardlog::assembly::standing::{State, standing};
use yardlog::codec::ROOT;
use yardlog::record::assembly::Ending;
use yardlog::record::body::{Body, Status, TaskState};
use yardlog::record::line::{GateId, StationGate, StationId};
use yardlog::write::Refusal;
use yardlog::write::back::back;
use yardlog::write::ship::{Pull, PullState, SHIPPED, Unshipped, pull};
use yardlog::{Actor, YardLog};

use super::{approved, pull as forge};
use crate::assembly::cycles::planned;
use crate::assembly::{asked, facts, read_back, try_write, write};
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
fn a_merged_pull_request_records_the_merge_ends_the_cycle_as_merged_and_closes_yard_log() {
    let mut log = approved();
    let before = log.clone();
    assert_eq!(
        pull(&mut log, &forge("merged", 13), &facts()),
        Err(Unshipped::NoMergeCommit)
    );
    assert_eq!(log, before);
    let merged = Pull {
        merge: Some(("m1".to_owned(), Some(at(20)))),
        ..forge("merged", 21)
    };
    pull(&mut log, &merged, &facts()).unwrap();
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
fn a_pull_request_whose_address_is_no_web_address_is_refused_and_changes_nothing() {
    let mut log = approved();
    let before = log.clone();
    for url in [
        "javascript:alert(document.domain)",
        "JavaScript://forge.example/%0Aalert(1)",
        "data:text/html,<script>alert(1)</script>",
        "file:///etc/passwd",
        "vbscript:msgbox(1)",
        "//forge.example/shelf/pull/7",
        "/shelf/pull/7",
        "forge.example/shelf/pull/7",
        "https:forge.example/shelf/pull/7",
        "https://",
        "https:///shelf/pull/7",
        " https://forge.example/shelf/pull/7",
        "https://forge.example/shelf/pull/7\n",
        "https://forge.example/shelf\t/pull/7",
        "java\tscript:alert(1)",
    ] {
        for state in ["open", "closed", "merged"] {
            let given = Pull {
                url: url.to_owned(),
                merge: Some(("m1".to_owned(), None)),
                ..forge(state, 13)
            };
            let refused = pull(&mut log, &given, &facts());
            assert_eq!(refused, Err(Unshipped::NotWeb), "{url:?} {state}");
            assert_eq!(log, before, "{url:?} {state}");
        }
    }
    for url in [
        "http://forge.example/shelf/pull/7",
        "HTTPS://forge.example/shelf/pull/7",
    ] {
        let given = Pull {
            url: url.to_owned(),
            ..forge("open", 13)
        };
        pull(&mut log, &given, &facts()).unwrap();
    }
}

#[test]
fn a_shipped_assembly_takes_no_further_pull_request_nor_batch() {
    let mut log = approved();
    let merged = Pull {
        merge: Some(("m1".to_owned(), None)),
        ..forge("merged", 13)
    };
    pull(&mut log, &merged, &facts()).unwrap();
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

/// The merge `m1` of the pull request 7, recorded by the main agent at `seconds`.
fn merged(seconds: u64) -> Pull {
    Pull {
        merge: Some(("m1".to_owned(), Some(at(seconds)))),
        ..forge("merged", seconds)
    }
}

/// The status of the stage, or the state and the reason of the task, `id` of `log`.
fn closing(log: &YardLog, id: &str) -> (&'static str, Option<String>) {
    match &log.find(&handle(id)).unwrap().current().body {
        Body::Stage(stage) => (stage.status.as_str(), None),
        Body::Task(task) => (task.state.as_str(), task.reason.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_write_that_ships_closes_each_stage_and_task_still_open_and_leaves_none_active() {
    let mut log = approved();
    let open = json!([
        {"id": "push", "kind": "task", "stage": "ship", "title": "Push", "state": "active"},
        {"id": "pull-base", "kind": "task", "stage": "ship", "title": "Pull the base",
         "state": "open"},
        {"id": "later", "kind": "stage", "title": "Later", "station": "ship", "status": "planned"}
    ]);
    write(&mut log, &open, &context(&main_agent(), 13));
    pull(&mut log, &merged(14), &facts()).unwrap();
    assert_eq!(closing(&log, "ship"), ("done", None));
    assert_eq!(closing(&log, "later"), ("dropped", None));
    assert_eq!(closing(&log, "push"), ("done", None));
    let (dropped, reason) = closing(&log, "pull-base");
    assert_eq!((dropped, reason.as_deref()), ("dropped", Some(SHIPPED)));
    let act = &log.assembly().unwrap().merged.as_ref().unwrap().act;
    for id in ["ship", "later", "push", "pull-base"] {
        assert_eq!(&log.find(&handle(id)).unwrap().current().act, act, "{id}");
    }
    let stages = log.stages.iter().map(|file| &file.stage);
    let active = stages.chain(log.blocks()).find(|block| {
        matches!(&block.current().body,
                 Body::Stage(stage) if stage.status == Status::Active)
            || matches!(&block.current().body,
                        Body::Task(task) if task.state == TaskState::Active)
    });
    assert_eq!(active.map(|block| block.id.to_string()), None);
}

#[test]
fn a_merge_is_recorded_at_the_station_a_return_left_it_at_and_ends_that_cycle_as_merged() {
    let mut log = approved();
    let request = log.find(&handle("ship-request")).unwrap().key;
    back(&mut log, &asked("order", "Wider.", 13), &facts()).unwrap();
    let before = log.clone();
    for state in ["open", "closed"] {
        let refused = pull(&mut log, &forge(state, 14), &facts()).unwrap_err();
        assert_eq!(refused, Unshipped::Unapproved);
        assert!(refused.to_string().contains("`ship-approved`"), "{refused}");
    }
    assert_eq!(log, before);
    pull(&mut log, &merged(15), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    let merge = assembly.merged.as_ref().unwrap();
    assert_eq!(merge.station.as_ref().map(StationId::as_str), Some("order"));
    assert_eq!(assembly.pulls.last().unwrap().request, request);
    let current = assembly.current().unwrap();
    let ended = current.end.as_ref().map(|end| &end.how);
    assert_eq!(
        (current.station.as_str(), ended),
        ("order", Some(&Ending::Merged))
    );
    assert!(log.is_closed());
    assert_eq!(standing(&log, false).unwrap().state, State::Shipped);
}

#[test]
fn a_merge_of_an_assembly_whose_ship_request_was_never_approved_is_refused_naming_the_gate() {
    let mut log = planned();
    let before = log.clone();
    let refused = pull(&mut log, &merged(13), &facts()).unwrap_err();
    assert_eq!(refused, Unshipped::Unapproved);
    assert!(refused.to_string().contains("`ship-approved`"), "{refused}");
    assert_eq!(log, before);
}

#[test]
fn a_merge_s_station_is_written_in_the_fifth_format_and_an_older_root_holding_it_does_not_read() {
    let mut log = approved();
    pull(&mut log, &merged(13), &facts()).unwrap();
    let merge = log.assembly().unwrap().merged.clone().unwrap();
    assert_eq!(merge.station.as_ref().map(StationId::as_str), Some("ship"));
    assert_eq!(read_back(&log).assembly().unwrap().merged, Some(merge));
    let root = &log
        .files()
        .into_iter()
        .find(|(name, _)| name == ROOT)
        .unwrap()
        .1;
    assert!(root.starts_with("format: yardlog/5\n"), "{root}");
    let older = root.replacen("yardlog/5", "yardlog/4", 1);
    let error = yardlog::codec::read_root(older.as_bytes()).unwrap_err();
    assert!(error.error.message.contains("`station`"), "{error}");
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

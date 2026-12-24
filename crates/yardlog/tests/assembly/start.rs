//! Starting an Assembly: Yard Log opened on the line `greenfield`, with a stage for each station
//! and the first cycle at Intent.

use yardlog::assembly::standing::{State, standing};
use yardlog::record::body::{Body, Status};
use yardlog::record::line::{GREENFIELD, StationGate};
use yardlog::write::start::{Start, start};

use super::started;
use crate::common::{at, main_agent};

#[test]
fn a_started_assembly_holds_its_name_and_the_line_greenfield_with_its_stations_in_order() {
    let log = started();
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.name, "A shelf for books");
    assert_eq!(assembly.line.name, GREENFIELD);
    let stations: Vec<(&str, &str)> = assembly
        .line
        .stations
        .iter()
        .map(|station| (station.id.as_str(), station.title.as_str()))
        .collect();
    assert_eq!(
        stations,
        [
            ("order", "Intent"),
            ("specify", "Specify"),
            ("build", "Build"),
            ("qa", "QA"),
            ("ship", "Ship")
        ]
    );
}

#[test]
fn an_assembly_started_with_no_name_or_a_blank_one_is_named_after_its_branch() {
    for (given, named) in [
        (None, "feat/shelf"),
        (Some(" \t"), "feat/shelf"),
        (Some("A shelf"), "A shelf"),
    ] {
        let (log, _) = start(&Start {
            branch: "feat/shelf".to_owned(),
            base: "develop".to_owned(),
            name: given.map(str::to_owned),
            at: at(0),
            agent: main_agent(),
            head: None,
        })
        .unwrap();
        assert_eq!(log.assembly().unwrap().name, named, "{given:?}");
    }
}

#[test]
fn the_line_greenfield_gives_each_station_its_gate_and_its_default_roles() {
    let log = started();
    let line = &log.assembly().unwrap().line;
    let gates: Vec<Option<(bool, &str)>> = line
        .stations
        .iter()
        .map(|station| {
            station.gate.as_ref().map(|gate| match gate {
                StationGate::Ends(id) => (true, id.as_str()),
                StationGate::Opens(id) => (false, id.as_str()),
            })
        })
        .collect();
    assert_eq!(
        gates,
        [
            Some((true, "intent-agreed")),
            Some((true, "spec-approved")),
            Some((false, "plan-approved")),
            None,
            Some((false, "ship-approved")),
        ]
    );
    let roles: Vec<Vec<&str>> = line
        .stations
        .iter()
        .map(|station| station.roles.iter().map(String::as_str).collect())
        .collect();
    assert_eq!(
        roles,
        [
            vec!["analyst"],
            vec!["analyst", "architect"],
            vec!["architect", "developer"],
            vec!["qa"],
            vec!["architect"],
        ]
    );
}

#[test]
fn a_started_assembly_has_a_stage_for_each_station_with_order_active() {
    let log = started();
    let stages: Vec<(String, Option<String>, Status)> = log
        .stages
        .iter()
        .map(|file| match &file.stage.current().body {
            Body::Stage(stage) => (
                file.stage.id.to_string(),
                stage.station.as_ref().map(ToString::to_string),
                stage.status,
            ),
            _ => unreachable!(),
        })
        .collect();
    let expected = [
        ("order", Status::Active),
        ("specify", Status::Planned),
        ("build", Status::Planned),
        ("qa", Status::Planned),
        ("ship", Status::Planned),
    ];
    for ((id, station, status), (want, want_status)) in stages.iter().zip(expected) {
        assert_eq!((id.as_str(), station.as_deref()), (want, Some(want)));
        assert_eq!(*status, want_status);
    }
    assert_eq!(stages.len(), 5);
}

#[test]
fn a_started_assembly_is_at_order_and_at_work_in_its_first_cycle() {
    let log = started();
    let standing = standing(&log, false).unwrap();
    assert_eq!(standing.station.unwrap().as_str(), "order");
    assert_eq!(standing.state, State::AtWork);
    let cycle = standing.cycle.unwrap();
    assert_eq!(cycle.head.as_deref(), Some("c0"));
    assert_eq!(cycle.act.actor.agent(), Some(&main_agent()));
    assert!(cycle.end.is_none());
}

#[test]
fn the_short_form_of_an_assembly_s_key_is_its_last_six_characters() {
    let log = started();
    let key = log.root.key.to_string();
    assert_eq!(log.root.key.short(), key[key.len() - 6..]);
}

#[test]
fn a_plain_yard_log_gives_no_assembly() {
    let log = crate::common::planned();
    assert!(log.assembly().is_none());
    assert!(standing(&log, false).is_none());
}

#[test]
fn an_assembly_whose_base_holds_its_yard_log_reads_as_shipped_at_no_station() {
    let log = started();
    let standing = standing(&log, true).unwrap();
    assert_eq!(standing.state, State::Shipped);
    assert!(standing.station.is_none());
}

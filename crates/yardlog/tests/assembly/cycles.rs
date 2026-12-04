//! How an Assembly moves along its line, cycle by cycle: the gate ending its station passes, or
//! the agent makes active a stage of the next station where no gate ends its own, and the cycle
//! ends with the head and the commits the caller gives.

use serde_json::json;
use yardlog::YardLog;
use yardlog::record::assembly::{Commit, Ending, FileChange};
use yardlog::record::body::Verdict;
use yardlog::write::Facts;

use super::{decide, facts, gated, move_to, pass, send, started};
use crate::common::{at, handle};

fn stations(log: &YardLog) -> Vec<&str> {
    log.assembly()
        .unwrap()
        .cycles
        .iter()
        .map(|cycle| cycle.station.as_str())
        .collect()
}

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

/// An Assembly whose gates intent agreed, spec approved and plan approved have passed, at
/// Build.
pub fn planned() -> YardLog {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    pass(&mut log, "build", "plan-approved", 7);
    log
}

fn commit() -> Commit {
    Commit {
        hash: "c1".to_owned(),
        subject: "Add the shelf".to_owned(),
        author: "Ada <ada@example.com>".to_owned(),
        at: at(1),
        files: vec![FileChange {
            path: "src/shelf.rs".to_owned(),
            added: 12,
            removed: 0,
        }],
    }
}

#[test]
fn an_assembly_moves_on_when_the_gate_that_ends_its_station_passes() {
    let mut log = started();
    assert_eq!(at_station(&log), "order");
    pass(&mut log, "order", "intent-agreed", 1);
    assert_eq!(at_station(&log), "specify");
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    assert_eq!(at_station(&log), "build");
    assert_eq!(stations(&log), ["order", "specify", "build"]);
}

#[test]
fn a_gate_that_opens_a_station_starts_no_cycle() {
    let log = planned();
    assert_eq!(stations(&log), ["order", "specify", "build"]);
}

#[test]
fn an_assembly_whose_station_no_gate_ends_moves_on_when_the_agent_makes_a_stage_of_the_next_active()
{
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    assert_eq!(at_station(&log), "qa");
    move_to(&mut log, "qa", "ship", 10);
    assert_eq!(stations(&log), ["order", "specify", "build", "qa", "ship"]);
}

#[test]
fn a_cycle_ended_by_its_station_s_gate_records_the_gate_and_the_act_of_its_approval() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    let given = Facts {
        head: Some("c2".to_owned()),
        commits: vec![commit()],
        ..facts()
    };
    decide(&mut log, "intent", Verdict::Approved, 2, &given);
    let assembly = log.assembly().unwrap();
    let first = &assembly.cycles[0];
    let end = first.end.as_ref().unwrap();
    let block = log.find(&handle("intent")).unwrap();
    let approval = block.responses.last().unwrap();
    assert_eq!(
        end.how,
        Ending::Gate {
            gate: yardlog::record::line::GateId::parse("intent-agreed").unwrap(),
            approval: approval.key,
        }
    );
    assert_eq!(end.act, approval.act);
    assert_eq!(end.head.as_deref(), Some("c2"));
    assert_eq!(end.commits, [commit()]);
    let next = &assembly.cycles[1];
    assert_eq!(next.act, approval.act);
    assert_eq!(next.head.as_deref(), Some("c2"));
    assert!(next.end.is_none());
}

#[test]
fn a_cycle_ended_by_a_stage_of_the_next_station_records_that_stage() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    let assembly = log.assembly().unwrap();
    let build = &assembly.cycles[2];
    let qa = log.find(&handle("qa")).unwrap().key.stage();
    assert_eq!(build.end.as_ref().unwrap().how, Ending::Stage(qa));
    assert_eq!(build.end.as_ref().unwrap().head.as_deref(), Some("c1"));
}

#[test]
fn a_cycle_in_which_no_commit_was_made_records_none() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    let end = log.assembly().unwrap().cycles[0].end.clone().unwrap();
    assert_eq!(end.commits, []);
}

#[test]
fn a_rejected_gate_ends_no_cycle() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    decide(&mut log, "intent", Verdict::Rejected, 2, &facts());
    assert_eq!(stations(&log), ["order"]);
    assert!(log.assembly().unwrap().cycles[0].end.is_none());
}

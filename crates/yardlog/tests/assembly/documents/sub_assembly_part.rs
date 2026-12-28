//! A sub-assembly's part of its main's approved spec diff, accepted in the main: a batch whose
//! `spec-change` view the caller found holding the part, recorded at the tree's state root, passes
//! the sub-assembly's gate spec approved by the person's approval of the main's spec diff, ending
//! its cycle at Specify as accepted in the main, pinning the view by its state root alone,
//! and starting its cycle at Build; any other view passes nothing. A spec diff the sub-assembly
//! sends of its own is refused.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::gates::{self, GateState};
use yardlog::assembly::{Facts, HeldPart, parts};
use yardlog::record::assembly::{Ending, Pin};
use yardlog::record::body::Status;
use yardlog::record::line::GateId;

use super::sub_assembly_start::{main_planned, recorded_sub, started_sub};
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{STATE_ROOT, facts, stage_of, try_write_given, view};
use crate::common::{at, context, handle, main_agent, subagent};

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

fn spec_approved() -> GateId {
    GateId::parse("spec-approved").unwrap()
}

#[test]
fn a_view_holding_the_part_at_the_state_root_passes_spec_approved_by_the_main_s_approval() {
    let mut main = main_planned();
    let sub = recorded_sub(&mut main);
    let accepted = parts::taken(&main, &sub).unwrap().accepted;
    let held = |view: &str| HeldPart {
        view: handle(view),
        accepted: accepted.clone(),
    };
    let write = |sub: &mut YardLog, given: &Facts, seconds: u64| {
        let batch = json!([view(&format!("view-{seconds}"), "specify")]);
        let context = context(&main_agent(), seconds);
        try_write_given(sub, &batch, &context, given).unwrap();
    };
    let mut unheld = sub.clone();
    write(&mut unheld, &facts(), 30);
    let elsewhere = Facts {
        state_root: Some("another".to_owned()),
        part: Some(held("view-31")),
        ..facts()
    };
    write(&mut unheld, &elsewhere, 31);
    assert_eq!(at_station(&unheld), "specify");
    assert_eq!(
        gates::state(&unheld, &spec_approved()),
        GateState::NotReached
    );
    let mut accepting = unheld.clone();
    let given = Facts {
        part: Some(held("view-32")),
        ..facts()
    };
    write(&mut accepting, &given, 32);
    assert_eq!(at_station(&accepting), "build");
    assert_eq!(
        gates::accepted(&accepting, &spec_approved()),
        Some(&accepted)
    );
    let assembly = accepting.assembly().unwrap();
    let specify = &assembly.cycles_in_order()[1];
    let how = &specify.end.as_ref().unwrap().how;
    assert_eq!(how, &Ending::Accepted(Box::new(accepted.clone())));
    assert_eq!(accepted.block, main.find(&handle("spec")).unwrap().key);
    let expected = Pin {
        act: specify.end.as_ref().unwrap().act.clone(),
        view: accepting.find(&handle("view-32")).unwrap().key,
        state_root: STATE_ROOT.to_owned(),
    };
    assert_eq!(assembly.pins, [expected]);
    assert_eq!(assembly.pins[0].act.at, at(32));
}

#[test]
fn a_sub_assembly_starts_at_specify_and_its_accepted_part_moves_its_stages_for_the_view_s_agent() {
    let mut main = main_planned();
    let sub = recorded_sub(&mut main);
    let starter = Some(main_agent());
    assert_eq!(stage_of(&sub, "order").0, Status::Done);
    assert_eq!(stage_of(&sub, "specify"), (Status::Active, starter));
    let accepted = parts::taken(&main, &sub).unwrap().accepted;
    let given = Facts {
        part: Some(HeldPart {
            view: handle("view-32"),
            accepted,
        }),
        ..facts()
    };
    let mut accepting = sub.clone();
    let batch = json!([view("view-32", "specify")]);
    try_write_given(&mut accepting, &batch, &context(&subagent(), 32), &given).unwrap();
    assert_eq!(at_station(&accepting), "build");
    assert_eq!(stage_of(&accepting, "specify").0, Status::Done);
    assert_eq!(
        stage_of(&accepting, "build"),
        (Status::Active, Some(subagent()))
    );
}

#[test]
fn a_sub_assembly_whose_start_its_main_s_task_does_not_record_takes_no_part() {
    let mut main = main_planned();
    // Its root names the task, as a start refused by the main's task would have left it.
    let unrecorded = started_sub(&main);
    let untasked = |main: &YardLog, sub: &YardLog| {
        let taken = parts::taken(main, sub);
        matches!(taken, Err(parts::Untaken::Untasked { .. }))
            && parts::named_for(main, sub).is_empty()
    };
    assert!(untasked(&main, &unrecorded), "the task records no start");
    let recorded = recorded_sub(&mut main);
    assert!(parts::taken(&main, &recorded).is_ok());
    assert!(!parts::named_for(&main, &recorded).is_empty());
    assert!(
        untasked(&main, &unrecorded),
        "the task records the start of another"
    );
}

#[test]
fn a_spec_diff_a_sub_assembly_sends_of_its_own_is_refused_saying_the_main_accepts_its_part() {
    let sub = started_sub(&main_planned());
    let spec = json!({"id": "spec", "kind": "approval", "stage": "specify", "title": "Spec",
                      "markdown": "Mine.", "gate": "spec-approved"});
    let found = refused_sent(&sub, &json!([view("view", "specify"), spec]));
    assert!(
        says(&found, "gate", "the main accepts the sub-assembly's part"),
        "{found:?}"
    );
}

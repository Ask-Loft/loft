//! A sub-assembly's part of its main's approved spec diff, accepted in the main: a batch whose
//! `spec-change` view the caller found holding the part, recorded at the tree's state root, passes
//! the sub-assembly's gate spec approved by the person's approval of the main's spec diff, ending
//! its cycle at Specify as accepted in the main, pinning the view by its state root and commit,
//! and starting its cycle at Build; any other view passes nothing. A spec diff the sub-assembly
//! sends of its own is refused.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::gates::{self, GateState};
use yardlog::assembly::{Facts, HeldPart, parts};
use yardlog::record::assembly::{Ending, Pin};
use yardlog::record::line::GateId;

use super::sub_assembly_start::{main_planned, started_sub};
use crate::assembly::refusals::{refused_sent, says};
use crate::assembly::{STATE_ROOT, facts, try_write_given, view};
use crate::common::{at, context, handle, main_agent};

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

fn spec_approved() -> GateId {
    GateId::parse("spec-approved").unwrap()
}

#[test]
fn a_view_holding_the_part_at_the_state_root_passes_spec_approved_by_the_main_s_approval() {
    let main = main_planned();
    let sub = started_sub(&main);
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
        commit: Some("0123abc".to_owned()),
    };
    assert_eq!(assembly.pins, [expected]);
    assert_eq!(assembly.pins[0].act.at, at(32));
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

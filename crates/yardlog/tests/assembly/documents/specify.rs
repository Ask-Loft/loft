//! Specify: the approval that serves spec approved follows a `spec-change` view recorded at the
//! tree's state root, and passing the gate pins that view as the Assembly's spec diff.

use serde_json::json;
use yardlog::YardLog;
use yardlog::record::body::Verdict;
use yardlog::write::back::{Back, back};
use yardlog::write::{Context, Facts};

use crate::assembly::{
    STATE_ROOT, decide, facts, faults, gated, move_to, pass, send, started, try_write, view,
};
use crate::common::{at, context, handle, main_agent};

/// An Assembly whose intent is agreed, at Specify.
fn specifying() -> YardLog {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    log
}

fn sending(seconds: u64) -> Context {
    Context {
        send: true,
        ..context(&main_agent(), seconds)
    }
}

const APPROVAL: fn() -> serde_json::Value = || gated("spec", "specify", "spec-approved", "Ok?");

#[test]
fn an_approval_serving_spec_approved_sent_with_no_view_of_the_state_root_is_refused_naming_it() {
    let mut log = specifying();
    let before = log.clone();
    let refused = try_write(&mut log, &json!([APPROVAL()]), &sending(5)).unwrap_err();
    let found = faults(&refused);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "gate");
    assert!(found[0].1.contains("`spec-change` view"), "{found:?}");
    assert_eq!(log, before);
}

#[test]
fn a_view_of_another_state_root_does_not_serve_and_an_approval_not_sent_is_written() {
    let mut log = specifying();
    let batch = json!([view("v1", "specify"), APPROVAL()]);
    let inputs = crate::common::inputs(&batch);
    let reports = inputs
        .iter()
        .map(|input| (input.id.clone(), Ok(crate::common::recorded())))
        .collect();
    let moved = Facts {
        state_root: Some("another".to_owned()),
        ..facts()
    };
    let refused =
        yardlog::write::write_with(&mut log, &inputs, &sending(5), &reports, &moved).unwrap_err();
    assert_eq!(faults(&refused)[0].0, "gate");
    let drafted = try_write(&mut log, &json!([APPROVAL()]), &context(&main_agent(), 5));
    assert!(drafted.is_ok(), "{drafted:?}");
}

#[test]
fn the_spec_diff_is_the_view_its_approved_version_followed_pinned_when_the_gate_passes() {
    let mut log = specifying();
    assert_eq!(log.assembly().unwrap().pins.len(), 0);
    pass(&mut log, "specify", "spec-approved", 5);
    let assembly = log.assembly().unwrap();
    let viewed = log.find(&handle("spec-view")).unwrap();
    let pin = &assembly.pins[0];
    assert_eq!(pin.view, viewed.key);
    assert_eq!(pin.state_root, STATE_ROOT);
    assert_eq!(pin.commit.as_deref(), Some("0123abc"));
    assert_eq!(pin.act.at, at(6));
}

#[test]
fn a_cycle_of_specify_sent_back_to_ends_with_a_new_spec_diff_approved_and_pinned_in_its_turn() {
    let mut log = crate::assembly::cycles::planned();
    let ret = Back {
        to: "specify".to_owned(),
        reason: "The spec misses the shelves' sizes.".to_owned(),
        at: at(20),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: yardlog::actor::act::Channel::Page,
        recorder: None,
    };
    back(&mut log, &ret, &facts()).unwrap();
    let again = json!([
        view("v2", "specify"),
        gated("spec-2", "specify", "spec-approved", "Again?")
    ]);
    send(&mut log, &again, 21);
    decide(&mut log, "spec-2", Verdict::Approved, 22, &facts());
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.pins.len(), 2);
    assert_eq!(assembly.pins[1].view, log.find(&handle("v2")).unwrap().key);
    assert_eq!(assembly.current().unwrap().station.as_str(), "build");
}

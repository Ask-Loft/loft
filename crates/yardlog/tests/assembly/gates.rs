//! An Assembly's gates and its intent, as a read derives them: a gate passes when the person
//! approves the block that serves it, waits on the person while that block is sent, and is not
//! reached otherwise; the intent is the version of its approval the person agreed.

use serde_json::json;
use yardlog::actor::act::{Actor, Channel};
use yardlog::assembly::gates::{self, GateState, intent};
use yardlog::input::read_batch;
use yardlog::record::body::{Body, Verdict};
use yardlog::record::line::GateId;
use yardlog::write::respond;

use super::{decide, facts, faults, gated, pass, send, started, try_write};
use crate::common::{at, context, handle, main_agent};

fn gate(id: &str) -> GateId {
    GateId::parse(id).unwrap()
}

#[test]
fn a_gate_passes_with_the_person_the_time_and_the_channel_of_the_approval() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    decide(&mut log, "intent", Verdict::Approved, 2, &facts());
    let (block, approval) = gates::passing(&log, &gate("intent-agreed")).unwrap();
    assert_eq!(block.id, handle("intent"));
    assert_eq!(approval.act.at, at(2));
    assert_eq!(approval.channel, Channel::Page);
    let Actor::Person { name, email } = &approval.act.actor else {
        panic!("{:?}", approval.act.actor)
    };
    assert_eq!((name.as_str(), email.as_str()), ("Ada", "ada@example.com"));
    assert_eq!(
        gates::state(&log, &gate("intent-agreed")),
        GateState::Passed
    );
}

#[test]
fn a_gate_whose_block_is_rejected_stays_unpassed() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    decide(&mut log, "intent", Verdict::Rejected, 2, &facts());
    assert_eq!(gates::passing(&log, &gate("intent-agreed")), None);
    assert_eq!(
        gates::state(&log, &gate("intent-agreed")),
        GateState::NotReached
    );
}

#[test]
fn a_gate_whose_block_is_sent_and_not_decided_waits_on_the_person() {
    let mut log = started();
    assert_eq!(
        gates::state(&log, &gate("intent-agreed")),
        GateState::NotReached
    );
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    assert_eq!(
        gates::state(&log, &gate("intent-agreed")),
        GateState::Waiting
    );
    assert_eq!(GateState::Waiting.as_str(), "waits on you");
}

#[test]
fn a_gate_whose_block_is_withdrawn_reads_as_not_reached_again() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    let submission = log.root.submissions.last().unwrap().key;
    respond::withdraw(&mut log, submission, main_agent(), at(2)).unwrap();
    assert_eq!(
        gates::state(&log, &gate("intent-agreed")),
        GateState::NotReached
    );
}

#[test]
fn an_agent_writing_the_outcome_of_a_block_that_serves_a_gate_is_refused_saying_only_the_person_passes_it()
 {
    let mut batch = gated("intent", "order", "intent-agreed", "Shelves.");
    batch["outcome"] = json!({"verdict": "approved"});
    let found = read_batch(&json!([batch])).unwrap_err();
    assert!(
        found.iter().any(|fault| fault.field == "outcome"
            && fault.message.contains("only the person passes a gate")),
        "{found:?}"
    );
}

#[test]
fn the_intent_is_the_version_the_person_agreed_and_a_rejected_version_is_not() {
    let mut log = started();
    let first = gated("intent", "order", "intent-agreed", "Shelves.");
    send(&mut log, &json!([first]), 1);
    decide(&mut log, "intent", Verdict::Rejected, 2, &facts());
    assert!(intent(&log).is_none());
    let second = gated("intent", "order", "intent-agreed", "Shelves, sorted.");
    send(&mut log, &json!([second]), 3);
    decide(&mut log, "intent", Verdict::Approved, 4, &facts());
    let (block, version) = intent(&log).unwrap();
    assert_eq!(block.id, handle("intent"));
    let Body::Approval(approval) = &version.body else {
        panic!("{:?}", version.body)
    };
    assert_eq!(approval.markdown, "Shelves, sorted.");
    assert_eq!(version.act.at, at(3));
}

#[test]
fn every_version_of_the_intent_is_kept_the_rejected_ones_included() {
    let mut log = started();
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    decide(&mut log, "intent", Verdict::Rejected, 2, &facts());
    send(
        &mut log,
        &json!([gated(
            "intent",
            "order",
            "intent-agreed",
            "Shelves, sorted."
        )]),
        3,
    );
    decide(&mut log, "intent", Verdict::Approved, 4, &facts());
    let block = log.find(&handle("intent")).unwrap();
    let kept: Vec<&str> = block
        .versions
        .iter()
        .map(|version| match &version.body {
            Body::Approval(approval) => approval.markdown.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(kept, ["Shelves.", "Shelves, sorted."]);
}

#[test]
fn rewriting_an_agreed_intent_while_the_assembly_is_past_order_is_refused_and_changes_nothing() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    let before = log.clone();
    let batch = json!([gated(
        "intent-agreed",
        "order",
        "intent-agreed",
        "Something else."
    )]);
    let refusal = try_write(&mut log, &batch, &context(&main_agent(), 5)).unwrap_err();
    assert_eq!(log, before);
    assert!(
        faults(&refusal)
            .iter()
            .any(|(field, message)| field == "markdown"
                && message.contains("only once the Assembly is sent back to Intent")),
        "{refusal:?}"
    );
}

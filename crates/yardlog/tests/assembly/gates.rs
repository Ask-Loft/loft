//! An Assembly's gates and its intent, as a read derives them: a gate passes when the person
//! approves the block that serves it, waits on the person while that block is sent, and is not
//! reached otherwise; the intent is the version of its approval the person agreed. A gate that
//! ends a station, once the Assembly moves on, marks that station's stages done and the next
//! station's active.

use serde_json::json;
use yardlog::actor::act::{Actor, Channel};
use yardlog::assembly::gates::{self, GateState, intent};
use yardlog::input::read_batch;
use yardlog::record::body::{Body, Status, Verdict};
use yardlog::record::line::GateId;
use yardlog::write::respond;

use yardlog::log::Block;
use yardlog::write::Context;
use yardlog::{Agent, YardLog};

use super::cycles::planned;
use super::{
    decide, facts, faults, gated, move_to, pass, prove, send, stage_of, started, try_write, view,
    work, write,
};
use crate::common::{answer, at, context, handle, main_agent, person, subagent};

fn gate(id: &str) -> GateId {
    GateId::parse(id).unwrap()
}

/// Writes `batch` as `agent` at `seconds` and sends it for the person's answers.
fn send_as(log: &mut YardLog, agent: &Agent, batch: &serde_json::Value, seconds: u64) {
    let context = Context {
        send: true,
        ..context(agent, seconds)
    };
    write(log, batch, &context);
}

#[test]
fn a_gate_that_ends_a_station_marks_its_active_stages_done_and_the_next_one_active_for_its_sender()
{
    let mut log = started();
    let brief = json!([{"id": "brief", "kind": "stage", "title": "Brief", "station": "order",
                        "status": "active"}]);
    write(&mut log, &brief, &context(&subagent(), 1));
    let intent = json!([gated("intent", "order", "intent-agreed", "Shelves.")]);
    send_as(&mut log, &subagent(), &intent, 2);
    decide(&mut log, "intent", Verdict::Approved, 3, &facts());
    assert_eq!(stage_of(&log, "order").0, Status::Done);
    assert_eq!(stage_of(&log, "brief").0, Status::Done);
    assert_eq!(
        stage_of(&log, "specify"),
        (Status::Active, Some(subagent()))
    );
    let spec = json!([
        view("spec-view", "specify"),
        gated("spec", "specify", "spec-approved", "")
    ]);
    send_as(&mut log, &main_agent(), &spec, 4);
    decide(&mut log, "spec", Verdict::Approved, 5, &facts());
    assert_eq!(stage_of(&log, "specify").0, Status::Done);
    assert_eq!(
        stage_of(&log, "build"),
        (Status::Active, Some(main_agent()))
    );
}

#[test]
fn where_the_next_station_has_more_than_one_stage_its_last_one_is_made_active() {
    let mut log = started();
    let more = json!([{"id": "sketch", "kind": "stage", "title": "Sketch", "station": "specify",
                       "status": "planned"}]);
    write(&mut log, &more, &context(&main_agent(), 1));
    pass(&mut log, "order", "intent-agreed", 2);
    assert_eq!(stage_of(&log, "specify").0, Status::Planned);
    assert_eq!(
        stage_of(&log, "sketch"),
        (Status::Active, Some(main_agent()))
    );
}

#[test]
fn while_another_block_waits_on_the_person_the_stages_change_only_once_the_assembly_moves_on() {
    let mut log = started();
    let both = json!([
        gated("intent", "order", "intent-agreed", "Shelves."),
        {"id": "shelf", "kind": "question", "stage": "order", "prompt": "Which shelf?",
         "header": "Shelf", "options": [{"label": "Top"}, {"label": "Bottom"}]}
    ]);
    send(&mut log, &both, 1);
    decide(&mut log, "intent", Verdict::Approved, 2, &facts());
    assert_eq!(stage_of(&log, "order").0, Status::Active);
    assert_eq!(stage_of(&log, "specify").0, Status::Planned);
    answer(&mut log, "shelf", "Top", &person(Channel::Page, 3));
    assert_eq!(stage_of(&log, "order").0, Status::Done);
    assert_eq!(
        stage_of(&log, "specify"),
        (Status::Active, Some(main_agent()))
    );
}

/// Each stage of `log`, with all its versions.
fn stages(log: &YardLog) -> Vec<Block> {
    log.stages.iter().map(|file| file.stage.clone()).collect()
}

#[test]
fn a_gate_that_opens_a_station_changes_no_stage() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    pass(&mut log, "specify", "spec-approved", 3);
    let plan = json!([
        gated("plan", "build", "plan-approved", "Steps."),
        work("open")
    ]);
    send(&mut log, &plan, 5);
    let before = stages(&log);
    decide(&mut log, "plan", Verdict::Approved, 6, &facts());
    assert_eq!(stages(&log), before);
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    prove(&mut log, 9);
    send(
        &mut log,
        &json!([gated("ship-request", "ship", "ship-approved", "Ready.")]),
        10,
    );
    let before = stages(&log);
    decide(&mut log, "ship-request", Verdict::Approved, 11, &facts());
    assert_eq!(stages(&log), before);
    assert_eq!(stage_of(&log, "qa").0, Status::Active);
    assert_eq!(stage_of(&log, "ship").0, Status::Planned);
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

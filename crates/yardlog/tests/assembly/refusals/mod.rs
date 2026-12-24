//! The rules a batch is held to for an Assembly's fields, each refusal changing nothing: a
//! stage's station, a block's gate, a stage's checks, who took a decision, an issue, and the
//! section only `loft yard assembly start` writes. `required` holds what a block is refused
//! without, and `order` the turn each station and gate of the line waits for.

mod order;
mod required;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::input::read_batch;
use yardlog::log::Given;
use yardlog::record::body::Verdict;
use yardlog::record::line::StationId;
use yardlog::write::Context;
use yardlog::write::respond::{self, Refused, Reply};

use super::{faults, started, try_write};
use crate::common::{context, handle, main_agent, person, planned};

/// The faults of `batch` written to `log`, which is left as it was.
pub fn refused(log: &YardLog, batch: &Value) -> Vec<(String, String)> {
    refused_with(log, batch, &context(&main_agent(), 5))
}

/// The faults of `batch` written to `log` and sent to the person, which is left as it was.
pub fn refused_sent(log: &YardLog, batch: &Value) -> Vec<(String, String)> {
    let sending = Context {
        send: true,
        ..context(&main_agent(), 5)
    };
    refused_with(log, batch, &sending)
}

fn refused_with(log: &YardLog, batch: &Value, context: &Context) -> Vec<(String, String)> {
    let mut written = log.clone();
    let refusal = try_write(&mut written, batch, context).unwrap_err();
    assert_eq!(&written, log, "a refused batch changed Yard Log");
    faults(&refusal)
}

pub fn says(found: &[(String, String)], field: &str, words: &str) -> bool {
    found
        .iter()
        .any(|(at, message)| at == field && message.contains(words))
}

#[test]
fn a_stage_of_a_plain_yard_log_written_with_a_station_is_refused() {
    let found = refused(
        &planned(),
        &json!([{"id": "s", "kind": "stage", "title": "S", "station": "order"}]),
    );
    assert!(
        says(&found, "station", "only an Assembly's stages"),
        "{found:?}"
    );
}

#[test]
fn a_stage_naming_no_station_of_the_line_is_refused_naming_the_stations() {
    let found = refused(
        &started(),
        &json!([{"id": "s", "kind": "stage", "title": "S", "station": "deploy"}]),
    );
    assert!(
        says(
            &found,
            "station",
            "`order`, `specify`, `build`, `qa`, `ship`"
        ),
        "{found:?}"
    );
}

#[test]
fn a_new_stage_of_an_assembly_that_names_no_station_is_refused_naming_the_stations() {
    let found = refused(
        &started(),
        &json!([{"id": "s", "kind": "stage", "title": "S"}]),
    );
    assert!(says(&found, "station", "is required"), "{found:?}");
    assert!(says(&found, "station", "`order`"), "{found:?}");
}

#[test]
fn a_stage_written_again_with_another_station_is_refused() {
    let found = refused(
        &started(),
        &json!([{"id": "order", "kind": "stage", "title": "Intent", "station": "build"}]),
    );
    assert!(says(&found, "station", "keeps its station"), "{found:?}");
}

#[test]
fn a_block_of_a_plain_yard_log_written_with_a_gate_is_refused() {
    let found = refused(
        &planned(),
        &json!([{"id": "a", "kind": "approval", "stage": "design", "title": "A", "markdown": "",
                 "gate": "intent-agreed"}]),
    );
    assert!(
        says(&found, "gate", "only an Assembly's blocks"),
        "{found:?}"
    );
}

#[test]
fn a_gate_its_kind_or_its_station_does_not_hold_is_refused_naming_the_gate_and_the_station() {
    let log = started();
    let at_build = refused(
        &log,
        &json!([{"id": "a", "kind": "approval", "stage": "build", "title": "A", "markdown": "",
                 "gate": "intent-agreed"}]),
    );
    assert!(says(&at_build, "gate", "`intent-agreed`"), "{at_build:?}");
    assert!(says(&at_build, "gate", "`build`"), "{at_build:?}");
    let as_approval = refused(
        &log,
        &json!([{"id": "a", "kind": "approval", "stage": "build", "title": "A", "markdown": "",
                 "gate": "plan-approved"}]),
    );
    assert!(says(&as_approval, "gate", "a `plan`"), "{as_approval:?}");
}

#[test]
fn a_stage_of_a_station_other_than_build_and_qa_written_with_checks_is_refused() {
    let found = refused(
        &started(),
        &json!([{"id": "order", "kind": "stage", "title": "Intent", "checks": ["cargo test"]}]),
    );
    assert!(says(&found, "checks", "`build` and `qa`"), "{found:?}");
}

#[test]
fn a_decision_of_an_assembly_written_without_saying_who_took_it_is_refused() {
    let found = refused(
        &started(),
        &json!([{"id": "d", "kind": "decision", "stage": "order", "title": "D",
                 "consequence": "C"}]),
    );
    assert!(says(&found, "takenBy", "says who took it"), "{found:?}");
}

#[test]
fn a_decision_of_a_plain_yard_log_may_leave_out_who_took_it() {
    let mut log = planned();
    crate::common::write(
        &mut log,
        &json!([{"id": "d", "kind": "decision", "stage": "design", "title": "D",
                 "consequence": "C"}]),
        &context(&main_agent(), 5),
    );
}

#[test]
fn an_issue_on_a_question_outside_qa_is_refused() {
    let found = refused(
        &started(),
        &json!([{"id": "q", "kind": "question", "stage": "build", "prompt": "P", "header": "H",
                 "issue": {"review": "Sags."}}]),
    );
    assert!(says(&found, "issue", "QA"), "{found:?}");
}

#[test]
fn an_issue_that_names_a_run_yard_log_does_not_hold_is_refused() {
    let found = refused(
        &started(),
        &json!([{"id": "q", "kind": "question", "stage": "qa", "prompt": "P", "header": "H",
                 "issue": {"run": "01a1646f-546d-7042-befd-ea4a4433bbd3"}}]),
    );
    assert!(says(&found, "issue", "names no run"), "{found:?}");
}

#[test]
fn a_task_whose_closes_names_a_block_that_is_not_an_issue_is_refused_naming_the_block() {
    let found = refused(
        &started(),
        &json!([
            {"id": "q", "kind": "question", "stage": "qa", "prompt": "P", "header": "H",
             "options": [{"label": "A"}, {"label": "B"}]},
            {"id": "t", "kind": "task", "stage": "build", "title": "Fix", "closes": "q"}
        ]),
    );
    assert!(says(&found, "closes", "names no issue `q`"), "{found:?}");
}

#[test]
fn a_batch_that_writes_an_assembly_section_is_refused_naming_the_command_that_starts_one() {
    for batch in [
        json!([{"id": "a", "kind": "assembly", "name": "Mine"}]),
        json!([{"id": "s", "kind": "stage", "title": "S", "assembly": {"name": "Mine"}}]),
    ] {
        let faults = read_batch(&batch).unwrap_err();
        assert!(
            faults
                .iter()
                .any(|fault| fault.message.contains("only `loft yard assembly start`")),
            "{faults:?}"
        );
    }
}

#[test]
fn a_batch_that_sets_a_parent_or_children_is_refused_saying_child_assemblies_come_later() {
    let faults = read_batch(&json!([
        {"id": "s", "kind": "stage", "title": "S", "parent": "x", "children": []}
    ]))
    .unwrap_err();
    assert_eq!(
        faults
            .iter()
            .filter(|fault| fault.message.contains("child Assemblies come later"))
            .count(),
        2
    );
}

#[test]
fn a_rejection_naming_a_station_after_its_block_s_is_refused_naming_the_stations_it_may_name() {
    let mut log = started();
    super::write(
        &mut log,
        &json!([{"id": "intent", "kind": "approval", "stage": "order", "title": "I",
                 "markdown": "A shelf.", "gate": "intent-agreed"}]),
        &context(&main_agent(), 1),
    );
    let before = log.clone();
    let intent = log.find(&handle("intent")).unwrap().key;
    let refused = respond::answer(
        &mut log,
        &[Reply {
            block: intent,
            given: Given::Outcome {
                verdict: Verdict::Rejected,
                reason: Some("No.".to_owned()),
                station: Some(StationId::parse("build").unwrap()),
            },
        }],
        &person(yardlog::Channel::Page, 2),
    )
    .unwrap_err();
    let Refused::Invalid { message, .. } = refused else {
        panic!("{refused:?}")
    };
    assert!(message.contains("`order`"), "{message}");
    assert_eq!(log, before);
}

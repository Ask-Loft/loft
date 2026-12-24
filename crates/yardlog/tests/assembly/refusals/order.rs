//! The turn each gate and station of the line waits for: a block that serves a gate is sent only
//! once the Assembly comes to that gate and until it leaves the gate's station, no station is
//! passed over, and QA starts once Build's tasks are done or dropped.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::write::back::{Back, back};
use yardlog::write::{Context, Facts, write_with};

use super::{refused, says};
use crate::assembly::cycles::planned;
use crate::assembly::{
    facts, faults, gated, move_to, moving, pass, send, started, try_write, view, work, write,
};
use crate::common::{at, context, inputs, main_agent};

/// The faults of `batch` sent to `log`, which is left as it was.
fn unsent(log: &YardLog, batch: &Value) -> Vec<(String, String)> {
    let sending = Context {
        send: true,
        ..context(&main_agent(), 30)
    };
    let mut written = log.clone();
    let refusal = try_write(&mut written, batch, &sending).unwrap_err();
    assert_eq!(&written, log, "a refused batch changed Yard Log");
    faults(&refusal)
}

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

#[test]
fn a_gate_s_block_is_not_sent_before_the_assembly_comes_to_the_gate() {
    let log = started();
    for (id, stage, gate, comes) in [
        ("spec", "specify", "spec-approved", "`specify`"),
        ("plan", "build", "plan-approved", "`build`"),
        ("request", "ship", "ship-approved", "`qa`"),
    ] {
        let batch = json!([
            view("spec-view", "specify"),
            gated(id, stage, gate, "Text."),
            work("open")
        ]);
        let found = unsent(&log, &batch);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            says(&found, "gate", "the Assembly is at `order`"),
            "{found:?}"
        );
        assert!(says(&found, "gate", comes), "{found:?}");
        // Written without sending it, it is a draft, which any station may hold.
        write(&mut log.clone(), &batch, &context(&main_agent(), 30));
    }
}

#[test]
fn a_gate_s_block_is_not_sent_once_the_assembly_has_left_the_gate_s_station() {
    let mut log = planned();
    let again = json!([
        view("spec-view-2", "specify"),
        gated("spec-2", "specify", "spec-approved", "Again.")
    ]);
    let found = unsent(&log, &again);
    assert!(says(&found, "gate", "has left `specify`"), "{found:?}");
    assert!(says(&found, "gate", "sends the Assembly back"), "{found:?}");

    let sent_back = Back {
        to: "specify".to_owned(),
        reason: "The spec is wrong.".to_owned(),
        at: at(20),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: yardlog::Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(&mut log, &sent_back, &facts()).unwrap();
    send(&mut log, &again, 21);
}

#[test]
fn a_stage_past_a_station_the_assembly_has_not_been_at_is_not_made_active() {
    let mut log = planned();
    let found = refused(
        &log,
        &json!([
            {"id": "build", "kind": "stage", "title": "Build", "status": "done"},
            {"id": "ship", "kind": "stage", "title": "Ship", "status": "active"},
            work("done")
        ]),
    );
    assert!(says(&found, "status", "after `qa`"), "{found:?}");
    move_to(&mut log, "build", "qa", 9);
    assert_eq!(at_station(&log), "qa");
}

#[test]
fn qa_starts_once_each_task_of_build_is_done_or_dropped_the_same_batch_included() {
    let left = json!([
        {"id": "build", "kind": "stage", "title": "Build", "status": "done"},
        {"id": "qa", "kind": "stage", "title": "QA", "status": "active"}
    ]);
    let found = refused(&planned(), &left);
    assert!(says(&found, "status", "`work`"), "{found:?}");

    let mut dropped = work("dropped");
    dropped["reason"] = json!("Bought one.");
    for finished in [work("done"), dropped] {
        let mut log = planned();
        let batch = [left.as_array().unwrap().clone(), vec![finished]].concat();
        write(&mut log, &Value::Array(batch), &context(&main_agent(), 9));
        assert_eq!(at_station(&log), "qa");
    }
}

#[test]
fn a_task_of_build_mirrored_from_an_agent_s_own_list_does_not_hold_qa_back() {
    let mut log = planned();
    let own = json!([{"id": "own", "kind": "task", "stage": "build", "title": "Own step",
                      "state": "open"}]);
    let mirrored = Facts {
        mirrored: true,
        ..facts()
    };
    let wrote = context(&main_agent(), 8);
    write_with(&mut log, &inputs(&own), &wrote, &[].into(), &mirrored).unwrap();
    write(&mut log, &moving("build", "qa"), &context(&main_agent(), 9));
    assert_eq!(at_station(&log), "qa");
}

#[test]
fn a_review_of_build_that_names_no_spec_node_does_not_hold_qa_back_whatever_its_state() {
    for state in ["open", "active", "done", "dropped"] {
        let mut log = planned();
        let mut review = json!({"id": "read", "kind": "task", "stage": "build", "type": "review",
                                "title": "Read the change", "state": state});
        if state == "dropped" {
            review["reason"] = json!("Read elsewhere.");
        }
        let batch = json!([work("done"), review]);
        write(&mut log, &batch, &context(&main_agent(), 8));
        write(&mut log, &moving("build", "qa"), &context(&main_agent(), 9));
        assert_eq!(at_station(&log), "qa", "{state}");
    }
}

#[test]
fn a_task_of_build_opened_once_the_assembly_is_at_qa_does_not_stop_a_stage_of_qa() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    pass(&mut log, "build", "plan-approved", 7);
    move_to(&mut log, "build", "qa", 9);
    let batch = json!([
        work("open"),
        {"id": "qa", "kind": "stage", "title": "QA", "status": "done"},
        {"id": "qa-2", "kind": "stage", "title": "QA again", "station": "qa", "status": "active"}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 10));
}

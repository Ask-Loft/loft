//! The rules an Assembly's line holds a batch to: no stage made active past a gate that has not
//! passed, no task made active before its station's opening gate, and each new stage among the
//! stages of its own station.

use serde_json::{Value, json};
use yardlog::YardLog;

use super::cycles::planned;
use super::{NODE, faults, move_to, moving, pass, started, try_write, write};
use crate::common::{context, main_agent};

/// The faults of `batch`, after checking that the refusal left Yard Log as it was.
fn refused(log: &YardLog, batch: &Value) -> Vec<(String, String)> {
    let mut written = log.clone();
    let refusal = try_write(&mut written, batch, &context(&main_agent(), 20)).unwrap_err();
    assert_eq!(&written, log, "a refused batch changed Yard Log");
    faults(&refusal)
}

fn names(found: &[(String, String)], field: &str, gate: &str) -> bool {
    found
        .iter()
        .any(|(at, message)| at == field && message.contains(&format!("`{gate}`")))
}

fn active_task(stage: &str) -> Value {
    json!([{"id": "t", "kind": "task", "stage": stage, "title": "T", "state": "active",
            "serves": [NODE]}])
}

fn stage_order(log: &YardLog) -> Vec<String> {
    log.stages
        .iter()
        .map(|file| file.stage.id.to_string())
        .collect()
}

#[test]
fn making_a_stage_past_order_active_before_the_intent_is_agreed_is_refused_naming_the_gate() {
    let log = started();
    for stage in ["specify", "build", "qa", "ship"] {
        let found = refused(&log, &moving("order", stage));
        assert!(
            names(&found, "status", "intent-agreed"),
            "{stage}: {found:?}"
        );
    }
}

#[test]
fn making_a_stage_past_specify_active_before_the_spec_is_approved_is_refused_naming_the_gate() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    for stage in ["build", "qa", "ship"] {
        let found = refused(&log, &moving("specify", stage));
        assert!(
            names(&found, "status", "spec-approved"),
            "{stage}: {found:?}"
        );
    }
}

#[test]
fn making_a_stage_of_qa_or_ship_active_before_the_plan_is_approved_is_refused_naming_the_gate() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    for stage in ["qa", "ship"] {
        let found = refused(&log, &moving("build", stage));
        assert!(
            names(&found, "status", "plan-approved"),
            "{stage}: {found:?}"
        );
    }
}

#[test]
fn making_a_task_of_build_active_before_the_plan_is_approved_is_refused_naming_the_gate() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    let found = refused(&log, &active_task("build"));
    assert!(names(&found, "state", "plan-approved"), "{found:?}");
    pass(&mut log, "build", "plan-approved", 7);
    write(&mut log, &active_task("build"), &context(&main_agent(), 9));
}

#[test]
fn making_a_task_of_ship_active_before_the_ship_request_is_approved_is_refused_naming_the_gate() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    move_to(&mut log, "qa", "ship", 10);
    let found = refused(&log, &active_task("ship"));
    assert!(names(&found, "state", "ship-approved"), "{found:?}");
}

#[test]
fn a_new_stage_of_build_goes_after_the_last_stage_of_build_and_before_the_first_of_qa() {
    let mut log = started();
    write(
        &mut log,
        &json!([
            {"id": "wire", "kind": "stage", "title": "Wire", "station": "build"},
            {"id": "polish", "kind": "stage", "title": "Polish", "station": "build"},
            {"id": "brief", "kind": "stage", "title": "Brief", "station": "order"}
        ]),
        &context(&main_agent(), 1),
    );
    assert_eq!(
        stage_order(&log),
        [
            "order", "brief", "specify", "build", "wire", "polish", "qa", "ship"
        ]
    );
}

#[test]
fn a_new_stage_placed_after_a_stage_of_another_station_is_refused_naming_the_station() {
    let found = refused(
        &started(),
        &json!([{"id": "wire", "kind": "stage", "title": "Wire", "station": "build",
                 "after": "qa"}]),
    );
    assert!(
        found
            .iter()
            .any(|(field, message)| field == "after" && message.contains("`qa`")),
        "{found:?}"
    );
}

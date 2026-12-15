//! The ship request waits on what QA has to show: a check declared, each declared check passing at
//! its last run there, the `trace` view of the current visit to QA, and no open issue.

use serde_json::json;
use yardlog::YardLog;
use yardlog::assembly::qa::{Closure, closure};
use yardlog::write::Context;
use yardlog::write::runs::start;

use super::qa::{at_qa, block, pick, raise, record, run};
use crate::assembly::{
    CHECK, NODE, faults, gated, move_to, moving, pass, started, try_write, write,
};
use crate::common::{at, context, main_agent};

/// The ship request, sent at `seconds`.
fn ship(log: &mut YardLog, seconds: u64) -> Result<(), Vec<(String, String)>> {
    let batch = json!([gated("ship-request", "ship", "ship-approved", "Ready.")]);
    let context = Context {
        send: true,
        ..context(&main_agent(), seconds)
    };
    try_write(log, &batch, &context)
        .map(|_| ())
        .map_err(|refusal| faults(&refusal))
}

/// The proof `id` recorded at QA at `seconds`.
fn prove(log: &mut YardLog, id: &str, seconds: u64) {
    record(log, id, "trace", &json!({"features": []}), seconds);
}

/// Asserts that the ship request sent at `seconds` is refused for one thing alone, which its
/// message names in `words`, and that the refusal changes nothing.
fn waits_only_for(log: &mut YardLog, words: &str, seconds: u64) {
    let before = log.clone();
    let found = ship(log, seconds).unwrap_err();
    assert_eq!(*log, before);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "gate");
    assert!(found[0].1.contains(words), "{found:?}");
}

#[test]
fn the_ship_request_is_refused_naming_each_check_and_issue_that_holds_it_and_nothing_changes() {
    let mut log = at_qa();
    prove(&mut log, "proof", 10);
    waits_only_for(&mut log, CHECK, 10);
    let failed = run(&mut log, 1, 11);
    waits_only_for(&mut log, CHECK, 13);
    let red = raise(&mut log, "red", &json!({"run": failed.to_string()}), 14);
    let sag = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 15);
    let passed = run(&mut log, 0, 16);
    assert_eq!(closure(&log, &block(&log, red)), Some(Closure::Run(passed)));
    waits_only_for(&mut log, "`sag`", 18);
    let done = json!([{"id": "fix", "kind": "task", "stage": "qa", "title": "Brace the shelf",
                       "state": "done", "closes": "sag"}]);
    write(&mut log, &done, &context(&main_agent(), 19));
    assert!(closure(&log, &block(&log, sag)).is_some());
    ship(&mut log, 20).unwrap();
}

#[test]
fn a_check_whose_last_run_was_interrupted_holds_the_ship_request_back_as_a_failed_one_does() {
    let mut log = at_qa();
    prove(&mut log, "proof", 9);
    run(&mut log, 0, 10);
    start(&mut log, &main_agent(), CHECK, at(12)).unwrap();
    waits_only_for(&mut log, CHECK, 13);
}

#[test]
fn the_ship_request_of_a_qa_that_declares_no_check_is_refused_asking_for_one() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    pass(&mut log, "build", "plan-approved", 7);
    move_to(&mut log, "build", "qa", 9);
    prove(&mut log, "proof", 10);
    waits_only_for(&mut log, "declares no check", 11);
}

#[test]
fn the_ship_request_waits_for_the_proof_of_the_current_visit_to_qa() {
    let mut log = at_qa();
    run(&mut log, 0, 10);
    waits_only_for(&mut log, "`trace`", 12);
    prove(&mut log, "proof", 12);
    ship(&mut log.clone(), 13).unwrap();

    let sag = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 13);
    pick(&mut log, sag, "Build", 14);
    write(
        &mut log,
        &moving("qa", "build"),
        &context(&main_agent(), 15),
    );
    pass(&mut log, "build", "plan-approved", 16);
    let mended = json!([{"id": "fix", "kind": "task", "stage": "build", "title": "Brace it",
                         "state": "done", "serves": [NODE], "closes": "sag"}]);
    write(&mut log, &mended, &context(&main_agent(), 18));
    move_to(&mut log, "build", "qa", 19);
    run(&mut log, 0, 20);
    waits_only_for(&mut log, "`trace`", 22);
    prove(&mut log, "proof-2", 22);
    ship(&mut log, 23).unwrap();
}

#[test]
fn the_proof_recorded_in_the_batch_that_sends_the_ship_request_counts() {
    let mut log = at_qa();
    run(&mut log, 0, 10);
    let batch = json!([
        {"id": "proof", "kind": "loft", "stage": "qa", "view": "trace"},
        gated("ship-request", "ship", "ship-approved", "Ready.")
    ]);
    let context = Context {
        send: true,
        ..context(&main_agent(), 12)
    };
    try_write(&mut log, &batch, &context).unwrap();
}

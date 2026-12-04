//! QA: an issue's options are QA and each station before it, which the write gives; answered with
//! an earlier station it sends the Assembly back there; it reads as closed by a later passing run,
//! a later `findings` view without its finding or a done task that closes it; the ship request
//! waits on every check of QA and every open issue; and the proof is the last `trace` view of
//! QA's last cycle.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::qa::{Closure, closure, proof};
use yardlog::input::read_batch;
use yardlog::log::{Block, Given};
use yardlog::record::assembly::Ending;
use yardlog::record::body::Body;
use yardlog::record::datum::Datum;
use yardlog::record::keys::{BlockKey, RunKey};
use yardlog::write::Context;
use yardlog::write::respond::{self, Reply};
use yardlog::write::runs::{end, start};

use crate::assembly::{
    facts, faults, gated, move_to, moving, pass, send, started, try_write, write,
};
use crate::common::{at, context, handle, inputs, main_agent, person, recorded};
use yardlog::actor::act::Channel;

/// The check the QA stage declares.
const CHECK: &str = "cargo nextest run";

/// A node of the specification a finding names.
const NODE: &str = "01a1646f-546d-7042-befd-ea4a4433bbd3";

/// An Assembly at QA, its stage `qa` active for the main agent and declaring [`CHECK`].
fn at_qa() -> YardLog {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    pass(&mut log, "build", "plan-approved", 7);
    let batch = json!([
        {"id": "build", "kind": "stage", "title": "build", "status": "done"},
        {"id": "qa", "kind": "stage", "title": "qa", "status": "active", "checks": [CHECK]}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 9));
    log
}

/// A run of [`CHECK`] by the main agent from `seconds`, ended a second later with `exit`.
fn run(log: &mut YardLog, exit: i64, seconds: u64) -> RunKey {
    let key = start(log, &main_agent(), CHECK, at(seconds)).unwrap().key;
    end(log, key, (&main_agent(), at(seconds + 1)), exit).unwrap();
    key
}

/// Sends the issue `id` at QA, standing on `issue`, at `seconds`.
fn raise(log: &mut YardLog, id: &str, issue: &Value, seconds: u64) -> BlockKey {
    let question = json!([{"id": id, "kind": "question", "stage": "qa",
                           "prompt": "The shelf sags.", "header": "Issue", "issue": issue}]);
    send(log, &question, seconds);
    log.find(&handle(id)).unwrap().key
}

/// The person answers the issue `key` with the station titled `label` at `seconds`.
fn pick(log: &mut YardLog, key: BlockKey, label: &str, seconds: u64) {
    let reply = Reply {
        block: key,
        given: Given::Answer {
            chosen: vec![label.to_owned()],
            words: None,
            notes: None,
        },
    };
    respond::answer_with(log, &[reply], &person(Channel::Page, seconds), &facts()).unwrap();
}

/// Records the `loft` view `view` as `id` at QA, its report `report`, at `seconds`.
fn record(log: &mut YardLog, id: &str, view: &str, report: &Value, seconds: u64) -> BlockKey {
    let batch = json!([{"id": id, "kind": "loft", "stage": "qa", "view": view}]);
    let reports: BTreeMap<_, _> = [(handle(id), Ok((recorded().0, Datum::from(report))))].into();
    let context = context(&main_agent(), seconds);
    yardlog::write::write_with(log, &inputs(&batch), &context, &reports, &facts()).unwrap();
    log.find(&handle(id)).unwrap().key
}

/// A `findings` report holding the finding of `LQ-002` on [`NODE`], or none.
fn findings(holding: bool) -> Value {
    let found = json!({"rule": "LQ-002", "subjects": [{"key": NODE, "label": "RQ-1"}]});
    let findings = if holding { vec![found] } else { Vec::new() };
    json!({"check": {"findings": findings}, "nodes": []})
}

fn block(log: &YardLog, key: BlockKey) -> Block {
    log.block(key).unwrap().1.clone()
}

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

#[test]
fn an_issue_s_options_are_qa_and_each_station_before_it_which_loft_gives() {
    let mut log = at_qa();
    let key = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 10);
    let asked = block(&log, key);
    let Body::Question(question) = &asked.current().body else {
        panic!("not a question");
    };
    let labels: Vec<&str> = (question.options.iter())
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(labels, ["QA", "Build", "Specify", "Order"]);
    assert!(!question.multiple);
    let mut faults = Vec::new();
    for (field, value) in [
        ("options", json!([{"label": "QA"}, {"label": "Build"}])),
        ("multiple", json!(true)),
    ] {
        let mut issue = json!({"id": "q", "kind": "question", "stage": "qa", "prompt": "P",
                               "header": "H", "issue": {"review": "Sags."}});
        issue[field] = value;
        let found = read_batch(&json!([issue])).unwrap_err();
        assert!(found.iter().any(|fault| fault.field == field), "{found:?}");
        faults.extend(found);
    }
    assert!(faults[0].message.contains("`loft` gives"), "{faults:?}");
}

#[test]
fn an_issue_answered_with_a_station_before_qa_ends_qa_s_cycle_as_sent_back_there() {
    let mut log = at_qa();
    let key = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 10);
    pick(&mut log, key, "Build", 11);
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.current().unwrap().station.as_str(), "build");
    let back = assembly.returns.last().unwrap();
    assert_eq!(
        (back.from.as_str(), back.to.as_str()),
        ("qa", "build"),
        "{back:?}"
    );
    assert_eq!(back.issue, Some(key));
    assert_eq!(back.rejection, None);
    assert_eq!(back.reason, "The shelf sags.");
    let qa = (assembly.cycles.iter())
        .find(|cycle| cycle.station.as_str() == "qa")
        .unwrap();
    assert_eq!(qa.end.as_ref().unwrap().how, Ending::Returned(back.key));

    let mut kept = at_qa();
    let key = raise(&mut kept, "sag", &json!({"review": "The shelf sags."}), 10);
    pick(&mut kept, key, "QA", 11);
    let assembly = kept.assembly().unwrap();
    assert_eq!(assembly.current().unwrap().station.as_str(), "qa");
    assert_eq!(assembly.returns.len(), 0);
}

#[test]
fn an_issue_reads_as_closed_once_a_later_run_of_its_check_passes_naming_that_run() {
    let mut log = at_qa();
    let earlier = run(&mut log, 0, 10);
    let failed = run(&mut log, 1, 12);
    let key = raise(&mut log, "red", &json!({"run": failed.to_string()}), 14);
    assert_eq!(closure(&log, &block(&log, key)), None);
    run(&mut log, 101, 15);
    assert_eq!(closure(&log, &block(&log, key)), None);
    let passed = run(&mut log, 0, 17);
    let closed = closure(&log, &block(&log, key));
    assert_eq!(closed, Some(Closure::Run(passed)));
    assert_ne!(closed, Some(Closure::Run(earlier)));
}

#[test]
fn an_issue_reads_as_closed_once_a_later_findings_view_no_longer_holds_its_finding() {
    let mut log = at_qa();
    record(&mut log, "lint", "findings", &findings(true), 10);
    let issue = json!({"view": "lint", "rule": "LQ-002", "node": NODE});
    let key = raise(&mut log, "vague", &issue, 11);
    assert_eq!(closure(&log, &block(&log, key)), None);
    record(&mut log, "lint-again", "findings", &findings(true), 12);
    assert_eq!(closure(&log, &block(&log, key)), None);
    let clean = record(&mut log, "lint-clean", "findings", &findings(false), 13);
    assert_eq!(closure(&log, &block(&log, key)), Some(Closure::View(clean)));
}

#[test]
fn an_issue_of_a_review_reads_as_closed_once_a_task_that_closes_it_is_done_naming_its_commit() {
    let mut log = at_qa();
    let key = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 10);
    let task = json!([{"id": "fix", "kind": "task", "stage": "qa", "title": "Brace the shelf",
                       "closes": "sag"}]);
    write(&mut log, &task, &context(&main_agent(), 11));
    assert_eq!(closure(&log, &block(&log, key)), None);
    let done = json!([{"id": "fix", "kind": "task", "stage": "qa", "title": "Brace the shelf",
                       "state": "done"}]);
    write(&mut log, &done, &context(&main_agent(), 12));
    let task = log.find(&handle("fix")).unwrap().key;
    assert_eq!(
        closure(&log, &block(&log, key)),
        Some(Closure::Task {
            task,
            commit: Some("c1".to_owned())
        })
    );
}

#[test]
fn the_ship_request_is_refused_naming_each_check_and_issue_that_holds_it_and_nothing_changes() {
    let mut log = at_qa();
    let before = log.clone();
    let found = ship(&mut log, 10).unwrap_err();
    assert_eq!(log, before);
    assert!(
        found
            .iter()
            .any(|(field, message)| field == "gate" && message.contains(CHECK)),
        "{found:?}"
    );
    let failed = run(&mut log, 1, 11);
    let before = log.clone();
    assert!(ship(&mut log, 13).is_err());
    assert_eq!(log, before);
    let key = raise(&mut log, "red", &json!({"run": failed.to_string()}), 14);
    let sag = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 15);
    let passed = run(&mut log, 0, 16);
    assert_eq!(closure(&log, &block(&log, key)), Some(Closure::Run(passed)));
    let before = log.clone();
    let found = ship(&mut log, 18).unwrap_err();
    assert_eq!(log, before);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("`sag`"), "{found:?}");
    let done = json!([{"id": "fix", "kind": "task", "stage": "qa", "title": "Brace the shelf",
                       "state": "done", "closes": "sag"}]);
    write(&mut log, &done, &context(&main_agent(), 19));
    assert!(closure(&log, &block(&log, sag)).is_some());
    ship(&mut log, 20).unwrap();
}

#[test]
fn a_check_whose_last_run_was_interrupted_holds_the_ship_request_back_as_a_failed_one_does() {
    let mut log = at_qa();
    run(&mut log, 0, 10);
    start(&mut log, &main_agent(), CHECK, at(12)).unwrap();
    let before = log.clone();
    let found = ship(&mut log, 13).unwrap_err();
    assert_eq!(log, before);
    assert!(
        found.iter().any(|(_, message)| message.contains(CHECK)),
        "{found:?}"
    );
}

#[test]
fn qa_s_proof_is_the_last_trace_view_of_its_last_cycle_and_a_cycle_without_one_has_none() {
    let mut log = at_qa();
    assert!(proof(&log).is_none());
    let trace = json!({"features": []});
    record(&mut log, "proof", "trace", &trace, 10);
    let last = record(&mut log, "proof-again", "trace", &trace, 11);
    assert_eq!(proof(&log).map(|block| block.key), Some(last));
    let key = raise(&mut log, "sag", &json!({"review": "The shelf sags."}), 12);
    pick(&mut log, key, "Build", 13);
    write(
        &mut log,
        &moving("qa", "build"),
        &context(&main_agent(), 14),
    );
    pass(&mut log, "build", "plan-approved", 15);
    write(
        &mut log,
        &moving("build", "qa"),
        &context(&main_agent(), 17),
    );
    assert_eq!(
        log.assembly().unwrap().current().unwrap().station.as_str(),
        "qa"
    );
    assert!(proof(&log).is_none(), "the proof of an earlier cycle of QA");
}

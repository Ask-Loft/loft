//! QA: an issue's options are QA and each station before it, which the write gives; answered with
//! an earlier station it sends the Assembly back there; it reads as closed by a later passing run,
//! a later `findings` view without its finding or a done task that closes it; the ship request
//! waits on every check of QA and every open issue; and the proof is the last `trace` view of
//! QA's last cycle.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::qa::{Closure, closure, proof};
use yardlog::assembly::returns::rejections_left_for;
use yardlog::input::read_batch;
use yardlog::log::{Block, Given};
use yardlog::record::assembly::{Ending, Return};
use yardlog::record::body::{Body, Verdict};
use yardlog::record::datum::Datum;
use yardlog::record::keys::{BlockKey, ReturnKey, RunKey};
use yardlog::record::line::StationId;
use yardlog::write::Context;
use yardlog::write::respond::{self, Reply};
use yardlog::write::runs::{end, start};

use crate::assembly::{
    decide, facts, faults, gated, move_to, moving, pass, read_back, rejection, send, started,
    try_write, view, write,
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

/// Sends together at QA a review's issue for each of `prompts`, each asking it, at `seconds`.
fn raise_all<const N: usize>(log: &mut YardLog, prompts: [&str; N], seconds: u64) -> [BlockKey; N] {
    let ids: [String; N] = std::array::from_fn(|at| format!("issue-{at}"));
    let questions: Vec<Value> = (ids.iter().zip(prompts))
        .map(|(id, prompt)| {
            json!({"id": id, "kind": "question", "stage": "qa", "prompt": prompt,
                   "header": "Issue", "issue": {"review": prompt}})
        })
        .collect();
    send(log, &Value::Array(questions), seconds);
    ids.map(|id| log.find(&handle(&id)).unwrap().key)
}

/// The person answers the issue `key` with the station titled `label` at `seconds`.
fn pick(log: &mut YardLog, key: BlockKey, label: &str, seconds: u64) {
    answer_together(log, &[(key, label, None)], seconds);
}

/// The person's answers to each issue of `picks` with the station titled as it names, and with
/// the words beside it where it gives any.
fn answers(picks: &[(BlockKey, &str, Option<&str>)]) -> Vec<Reply> {
    (picks.iter())
        .map(|(key, label, words)| Reply {
            block: *key,
            given: Given::Answer {
                chosen: vec![(*label).to_owned()],
                words: words.map(str::to_owned),
                notes: None,
            },
        })
        .collect()
}

/// The person gives `replies` together on the page at `seconds`.
fn reply(log: &mut YardLog, replies: &[Reply], seconds: u64) {
    respond::answer_with(log, replies, &person(Channel::Page, seconds), &facts()).unwrap();
}

/// The person answers together, at `seconds`, each issue of `picks` with the station titled as it
/// names, and with the words beside it where it gives any.
fn answer_together(log: &mut YardLog, picks: &[(BlockKey, &str, Option<&str>)], seconds: u64) {
    reply(log, &answers(picks), seconds);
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
    assert_eq!(back.issues, [key]);
    assert!(back.rejections.is_empty(), "{:?}", back.rejections);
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

/// An Assembly at QA where three issues were raised together and the person answered them
/// together, each with the station titled as `stations` names at its place.
fn answered(stations: [&str; 3]) -> (YardLog, [BlockKey; 3]) {
    let mut log = at_qa();
    let prompts = ["The shelf sags.", "The legs wobble.", "The label is wrong."];
    let issues = raise_all(&mut log, prompts, 10);
    let picks: Vec<_> = (issues.iter().zip(stations))
        .map(|(key, station)| (*key, station, None))
        .collect();
    answer_together(&mut log, &picks, 11);
    (log, issues)
}

#[test]
fn issues_answered_together_with_stations_before_qa_send_the_assembly_back_once_to_the_earliest_naming_each()
 {
    let (log, [sag, wobble, _]) = answered(["Build", "Build", "QA"]);
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.current().unwrap().station.as_str(), "build");
    assert_eq!(assembly.returns.len(), 1, "{:?}", assembly.returns);
    let back = &assembly.returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "build"));
    assert_eq!(back.issues, [sag, wobble]);
    let qa = (assembly.cycles.iter())
        .find(|cycle| cycle.station.as_str() == "qa")
        .unwrap();
    assert_eq!(qa.end.as_ref().unwrap().how, Ending::Returned(back.key));

    let (log, [sag, wobble, label]) = answered(["Build", "Specify", "Build"]);
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.current().unwrap().station.as_str(), "specify");
    assert_eq!(assembly.returns.len(), 1, "{:?}", assembly.returns);
    let back = &assembly.returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "specify"));
    assert_eq!(back.issues, [sag, wobble, label]);
}

#[test]
fn the_return_s_reason_gives_each_issue_it_names_by_its_prompt_followed_by_the_person_s_words() {
    let mut log = at_qa();
    let [sag, wobble] = raise_all(&mut log, ["The shelf sags.", "The legs wobble."], 10);
    let picks = [
        (sag, "Build", Some("Use a thicker board.")),
        (wobble, "Build", None),
    ];
    answer_together(&mut log, &picks, 11);
    let back = log.assembly().unwrap().returns.last().unwrap();
    assert_eq!(
        back.reason,
        "The shelf sags.\n\nUse a thicker board.\n\nThe legs wobble."
    );
}

/// An Assembly at QA where the person rejected its summary naming `to`, where they named a
/// station, with `reason` and, in the same answers, answered the issue that the shelf sags with
/// Specify; with the summary and the issue.
fn rejected_with_an_issue(to: Option<&str>, reason: &str) -> (YardLog, BlockKey, BlockKey) {
    let mut log = at_qa();
    let sent = json!([
        {"id": "summary", "kind": "approval", "stage": "qa", "title": "Summary",
         "markdown": "Every check passes."},
        {"id": "sag", "kind": "question", "stage": "qa", "prompt": "The shelf sags.",
         "header": "Issue", "issue": {"review": "The shelf sags."}}
    ]);
    send(&mut log, &sent, 10);
    let [summary, sag] = ["summary", "sag"].map(|id| log.find(&handle(id)).unwrap().key);
    let rejected = rejection(summary, to, Some(reason));
    let replies = [&[rejected][..], &answers(&[(sag, "Specify", None)])].concat();
    reply(&mut log, &replies, 11);
    (log, summary, sag)
}

#[test]
fn a_rejection_naming_a_station_given_together_with_issues_answered_with_stations_joins_their_one_return()
 {
    let (log, summary, sag) = rejected_with_an_issue(Some("build"), "Redo the importer.");
    let rejection = block(&log, summary).responses[0].key;
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.current().unwrap().station.as_str(), "specify");
    assert_eq!(assembly.returns.len(), 1, "{:?}", assembly.returns);
    let back = &assembly.returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "specify"));
    assert_eq!(back.rejections, [rejection]);
    assert_eq!(back.issues, [sag]);
    assert_eq!(back.reason, "Redo the importer.\n\nThe shelf sags.");
}

#[test]
fn a_rejection_naming_qa_given_with_an_issue_sent_back_goes_with_the_return_to_qa_s_next_cycle() {
    let (mut log, summary, _) = rejected_with_an_issue(Some("qa"), "Redo the report.");
    let given = block(&log, summary).responses[0].key;
    let back = &log.assembly().unwrap().returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "specify"));
    assert_eq!(back.rejections, [given]);
    assert_eq!(back.reason, "Redo the report.\n\nThe shelf sags.");
    let left = |log: &YardLog, station: &str, reasons: &[&str]| {
        let cycle = log.assembly().unwrap().current().unwrap();
        assert_eq!(cycle.station.as_str(), station);
        let left = rejections_left_for(log, cycle);
        assert_eq!(
            left.iter().map(|each| each.reason).collect::<Vec<_>>(),
            reasons
        );
    };
    left(&log, "specify", &[]);
    send(
        &mut log,
        &json!([
            view("spec-view-2", "specify"),
            gated("spec-2", "specify", "spec-approved", "Again.")
        ]),
        12,
    );
    decide(&mut log, "spec-2", Verdict::Approved, 13, &facts());
    left(&log, "build", &[]);
    pass(&mut log, "build", "plan-approved", 14);
    move_to(&mut log, "build", "qa", 16);
    left(&log, "qa", &["Redo the report."]);
}

#[test]
fn a_rejection_naming_no_station_given_with_an_issue_sent_back_goes_with_the_return_as_one_naming_qa()
 {
    let (log, summary, _) = rejected_with_an_issue(None, "Redo the report.");
    let given = &block(&log, summary).responses[0];
    assert!(
        matches!(&given.given, Given::Outcome { station: Some(station), .. } if station.as_str() == "qa"),
        "{given:?}"
    );
    let back = &log.assembly().unwrap().returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "specify"));
    assert_eq!(back.rejections, [given.key]);
    assert_eq!(back.reason, "Redo the report.\n\nThe shelf sags.");
}

#[test]
fn a_return_recorded_naming_only_the_first_of_the_issues_answered_with_it_reads_as_naming_each() {
    let (mut log, [sag, wobble, _]) = answered(["Build", "Build", "QA"]);
    log.root.assembly.as_mut().unwrap().returns[0].issues = vec![sag];
    let read = read_back(&log);
    assert_eq!(read.assembly().unwrap().returns[0].issues, [sag, wobble]);

    let (mut log, [sag, wobble, label]) = answered(["Build", "Specify", "Build"]);
    // An earlier `loft` sent it back to Build for the first issue, then from there to Specify
    // for the second, and named nothing for the third.
    let returns = &mut log.root.assembly.as_mut().unwrap().returns;
    let build = StationId::parse("build").unwrap();
    let later = Return {
        key: ReturnKey::mint(),
        from: build.clone(),
        issues: vec![wobble],
        ..returns[0].clone()
    };
    returns[0].to = build;
    returns[0].issues = vec![sag];
    returns.push(later);
    let read = read_back(&log);
    let returns = &read.assembly().unwrap().returns;
    assert_eq!(returns[0].issues, [sag, label]);
    assert_eq!(returns[1].issues, [wobble]);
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

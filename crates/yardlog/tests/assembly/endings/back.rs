//! Sending an Assembly back: by the person, or by a rejection that names an earlier station. A
//! return ends the cycle as sent back, starts one at the station it names and unpasses the gates
//! from there on, keeping every outcome; a return to no earlier station, or with no reason, is
//! refused and records nothing.

use yardlog::YardLog;
use yardlog::actor::act::{Actor, Channel};
use yardlog::assembly::gates::{GateState, state};
use yardlog::log::Given;
use yardlog::record::body::Verdict;
use yardlog::record::line::{GateId, StationId};
use yardlog::write::back::{Back, Unreturned, back};
use yardlog::write::respond;

use crate::assembly::cycles::planned;
use crate::assembly::{
    approval, facts, faults, gated, move_to, pass, rejection, send, started, try_write, view, work,
    write,
};
use crate::common::{at, context, handle, main_agent, person};

const GATES: [&str; 4] = [
    "intent-agreed",
    "spec-approved",
    "plan-approved",
    "ship-approved",
];

fn station(id: &str) -> StationId {
    StationId::parse(id).unwrap()
}

/// The person's return to `to` with `reason`, recorded in the chat by the main agent at
/// `seconds`.
fn asked(to: &str, reason: &str, seconds: u64) -> Back {
    Back {
        to: to.to_owned(),
        reason: reason.to_owned(),
        at: at(seconds),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    }
}

fn send_back(log: &mut YardLog, to: &str, seconds: u64) {
    back(log, &asked(to, "The spec is wrong.", seconds), &facts()).unwrap();
}

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

fn passed(log: &YardLog) -> Vec<bool> {
    GATES
        .map(|gate| state(log, &GateId::parse(gate).unwrap()) == GateState::Passed)
        .to_vec()
}

/// The person rejects the block `id` on the page at `seconds`, naming `to` with `reason`.
fn reject(
    log: &mut YardLog,
    id: &str,
    to: Option<&str>,
    reason: Option<&str>,
    seconds: u64,
) -> Result<(), respond::Refused> {
    let reply = rejection(log.find(&handle(id)).unwrap().key, to, reason);
    respond::answer_with(log, &[reply], &person(Channel::Terminal, seconds), &facts()).map(|_| ())
}

#[test]
fn any_station_before_the_assembly_s_own_may_be_named_order_included() {
    for to in ["order", "specify"] {
        let mut log = planned();
        send_back(&mut log, to, 20);
        assert_eq!(at_station(&log), to);
    }
}

#[test]
fn a_return_ends_the_cycle_as_sent_back_and_starts_one_at_the_station_it_names() {
    let mut log = planned();
    send_back(&mut log, "specify", 20);
    let assembly = log.assembly().unwrap();
    let ret = &assembly.returns[0];
    let ended = assembly.cycles[2].end.as_ref().unwrap();
    assert_eq!(
        ended.how,
        yardlog::record::assembly::Ending::Returned(ret.key)
    );
    assert_eq!(ended.head.as_deref(), Some("c1"));
    let current = assembly.current().unwrap();
    assert_eq!(current.station.as_str(), "specify");
    assert_eq!(current.act, ret.deed.act);
}

#[test]
fn an_assembly_sent_back_to_order_reads_every_gate_as_not_passed_until_approved_again() {
    let mut log = planned();
    send_back(&mut log, "order", 20);
    assert_eq!(passed(&log), [false; 4]);
    pass(&mut log, "order", "intent-agreed", 21);
    assert_eq!(passed(&log), [true, false, false, false]);
    assert_eq!(at_station(&log), "specify");
}

#[test]
fn an_assembly_sent_back_to_build_unpasses_plan_and_ship_and_keeps_intent_and_spec() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    send_back(&mut log, "build", 20);
    assert_eq!(passed(&log), [true, true, false, false]);
}

#[test]
fn the_approvals_that_passed_the_unpassed_gates_keep_their_outcomes() {
    let mut log = planned();
    send_back(&mut log, "order", 20);
    let intent = log.find(&handle("intent-agreed")).unwrap();
    assert!(intent.responses.iter().any(|response| matches!(
        response.given,
        Given::Outcome {
            verdict: Verdict::Approved,
            ..
        }
    )));
}

#[test]
fn the_return_records_the_person_the_time_the_channel_both_stations_and_the_reason() {
    let mut log = planned();
    send_back(&mut log, "specify", 20);
    let ret = &log.assembly().unwrap().returns[0];
    assert_eq!(
        ret.deed.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned()
        }
    );
    assert_eq!(ret.deed.act.at, at(20));
    assert_eq!(ret.deed.channel, Some(Channel::Terminal));
    assert_eq!(ret.deed.recorder, Some(main_agent()));
    assert_eq!((ret.from.as_str(), ret.to.as_str()), ("build", "specify"));
    assert_eq!(ret.reason, "The spec is wrong.");
    assert!(ret.rejections.is_empty(), "{:?}", ret.rejections);
}

#[test]
fn a_return_to_a_station_not_before_the_assembly_s_is_refused_naming_those_it_may_go_to() {
    let mut log = planned();
    let before = log.clone();
    for to in ["build", "qa", "nowhere", "Not an id"] {
        let refused = back(&mut log, &asked(to, "Why not.", 20), &facts()).unwrap_err();
        assert_eq!(
            refused,
            Unreturned::NotBefore {
                at: station("build"),
                before: "`order`, `specify`".to_owned()
            }
        );
        assert!(refused.to_string().contains("`order`, `specify`"));
    }
    let mut first = started();
    let refused = back(&mut first, &asked("order", "Why not.", 20), &facts()).unwrap_err();
    assert_eq!(
        refused,
        Unreturned::First {
            at: station("order")
        }
    );
    assert_eq!(log, before);
}

#[test]
fn a_return_with_no_reason_is_refused_asking_for_it_and_records_nothing() {
    let mut log = planned();
    let before = log.clone();
    let refused = back(&mut log, &asked("specify", "  ", 20), &facts()).unwrap_err();
    assert_eq!(refused, Unreturned::NoReason);
    assert!(refused.to_string().contains("reason"));
    assert_eq!(log, before);
}

#[test]
fn a_plain_yard_log_is_not_sent_back() {
    let mut log = YardLog::open("feat/x", "develop", at(0), main_agent());
    let refused = back(&mut log, &asked("order", "Why.", 20), &facts()).unwrap_err();
    assert_eq!(refused, Unreturned::Plain);
}

/// The station the person's latest outcome of the block `id` names, where it names one.
fn named<'a>(log: &'a YardLog, id: &str) -> Option<&'a str> {
    let block = log.find(&handle(id)).unwrap();
    match &block.responses.last()?.given {
        Given::Outcome { station, .. } => station.as_ref().map(StationId::as_str),
        Given::Answer { .. } => None,
    }
}

#[test]
fn a_rejection_that_names_no_station_is_recorded_naming_the_assembly_s_current_station() {
    let mut log = planned();
    send(
        &mut log,
        &serde_json::json!([gated("plan-2", "build", "plan-approved", "Again.")]),
        20,
    );
    reject(&mut log, "plan-2", None, Some("Not this way."), 21).unwrap();
    assert_eq!(at_station(&log), "build");
    assert_eq!(log.assembly().unwrap().returns.len(), 0);
    assert_eq!(named(&log, "plan-2"), Some("build"));

    let mut log = planned();
    let aside = serde_json::json!([
        {"id": "aside", "kind": "plan", "stage": "specify", "title": "Aside",
         "markdown": "Also this?"}
    ]);
    send(&mut log, &aside, 20);
    reject(&mut log, "aside", None, Some("Not this."), 21).unwrap();
    assert_eq!(at_station(&log), "build");
    assert_eq!(log.assembly().unwrap().returns.len(), 0);
    assert_eq!(named(&log, "aside"), Some("build"));
}

#[test]
fn a_rejection_that_names_an_earlier_station_sends_the_assembly_back_with_its_reason() {
    let mut log = planned();
    send(
        &mut log,
        &serde_json::json!([gated("plan-2", "build", "plan-approved", "Again.")]),
        20,
    );
    reject(
        &mut log,
        "plan-2",
        Some("specify"),
        Some("The spec is wrong."),
        21,
    )
    .unwrap();
    assert_eq!(at_station(&log), "specify");
    let ret = &log.assembly().unwrap().returns[0];
    assert_eq!(ret.reason, "The spec is wrong.");
    assert_eq!(ret.deed.channel, Some(Channel::Terminal));
    assert_eq!(ret.deed.recorder, None);
    let rejection = log
        .find(&handle("plan-2"))
        .unwrap()
        .responses
        .last()
        .unwrap();
    assert_eq!(ret.rejections, [rejection.key]);
}

#[test]
fn rejections_given_together_send_the_assembly_back_once_to_the_earliest_and_record_every_one() {
    let mut log = planned();
    let asked = serde_json::json!([
        {"id": "a", "kind": "approval", "stage": "build", "title": "A", "markdown": "A?"},
        {"id": "b", "kind": "approval", "stage": "build", "title": "B", "markdown": "B?"}
    ]);
    send(&mut log, &asked, 20);
    let [a, b] = ["a", "b"].map(|id| log.find(&handle(id)).unwrap().key);
    let replies = [
        rejection(a, Some("specify"), Some("Fix A.")),
        rejection(b, Some("order"), Some("Fix B.")),
    ];
    respond::answer_with(&mut log, &replies, &person(Channel::Page, 21), &facts()).unwrap();
    assert_eq!(at_station(&log), "order");
    let returns = &log.assembly().unwrap().returns;
    assert_eq!(returns.len(), 1, "{returns:?}");
    let given = [a, b].map(|key| log.block(key).unwrap().1.responses[0].key);
    assert_eq!(returns[0].rejections, given);
    assert_eq!(returns[0].reason, "Fix A.\n\nFix B.");
}

#[test]
fn an_approval_given_with_answers_that_send_the_assembly_back_passes_no_gate_the_return_unpasses() {
    for approval_first in [true, false] {
        let mut log = started();
        pass(&mut log, "order", "intent-agreed", 1);
        move_to(&mut log, "order", "specify", 3);
        let asked = serde_json::json!([
            view("spec-view", "specify"),
            gated("spec", "specify", "spec-approved", "Agreed."),
            {"id": "q", "kind": "plan", "stage": "specify", "title": "Q", "markdown": "Q?"}
        ]);
        send(&mut log, &asked, 20);
        let [spec, q] = ["spec", "q"].map(|id| log.find(&handle(id)).unwrap().key);
        let approved = approval(spec);
        let rejected = rejection(q, Some("order"), Some("The intent is wrong."));
        let replies = if approval_first {
            [approved, rejected]
        } else {
            [rejected, approved]
        };
        respond::answer_with(&mut log, &replies, &person(Channel::Page, 21), &facts()).unwrap();
        assert_eq!(
            at_station(&log),
            "order",
            "approval first: {approval_first}"
        );
        let assembly = log.assembly().unwrap();
        assert!(assembly.current().unwrap().end.is_none());
        assert!(assembly.pins.is_empty(), "{:?}", assembly.pins);
        assert_eq!(passed(&log), [false; 4]);
    }
}

#[test]
fn a_stage_a_return_left_active_is_refused_when_written_active_again_before_its_gates_pass() {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    send_back(&mut log, "build", 20);
    let again = serde_json::json!([
        {"id": "qa", "kind": "stage", "title": "QA", "status": "active"}, work("done")
    ]);
    let before = log.clone();
    let refusal = try_write(&mut log, &again, &context(&main_agent(), 21)).unwrap_err();
    let found = faults(&refusal);
    let names = |(field, message): &(String, String)| {
        field == "status" && message.contains("`plan-approved`")
    };
    assert!(found.iter().any(names), "{found:?}");
    assert_eq!(log, before);
    pass(&mut log, "build", "plan-approved", 22);
    write(&mut log, &again, &context(&main_agent(), 24));
    assert_eq!(at_station(&log), "qa");
}

#[test]
fn a_rejection_that_sends_the_assembly_back_with_no_reason_is_refused_in_the_terminal_too() {
    let mut log = planned();
    send(
        &mut log,
        &serde_json::json!([gated("plan-2", "build", "plan-approved", "Again.")]),
        20,
    );
    let before = log.clone();
    let refused = reject(&mut log, "plan-2", Some("specify"), None, 21).unwrap_err();
    assert!(refused.to_string().contains("reason"), "{refused}");
    assert_eq!(log, before);
}

//! A sub-assembly goes back no further than Build: its intent and its spec diff change in its
//! main, so a return to Order or Specify that the person asks for, a rejection that names one,
//! and an issue's options leave them out, saying to send the main back instead, and change
//! nothing. A return to Specify that Yard Client makes itself, where the main's revised spec diff
//! changed the sub-assembly's part, is not refused.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::{Facts, HeldPart, parts, qa};
use yardlog::record::line::{Line, StationId};
use yardlog::write::back::{Back, Unreturned, back, back_by_yard};
use yardlog::write::respond::{self, Refused};

use crate::assembly::documents::sub_assembly_start::{main_planned, recorded_sub, started_sub};
use crate::assembly::{facts, gated, move_to, rejection, send, try_write_given, view, work};
use crate::common::{at, context, handle, main_agent, person};

/// The words every refusal of a sub-assembly's return says.
const SEND_THE_MAIN: &str = "its intent and its spec diff change in its main Assembly, so it goes \
     back no further than Build; send the main Assembly back instead";

/// The person's return to `to`, recorded in the chat by the main agent at `seconds`.
fn asked(to: &str, seconds: u64) -> Back {
    Back {
        to: to.to_owned(),
        reason: "The part is wrong.".to_owned(),
        at: at(seconds),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    }
}

fn at_station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

/// A sub-assembly at Build: its view at Specify held its part of its main's approved spec diff,
/// which passed its gate spec approved by the person's approval of the main's spec diff.
fn building() -> YardLog {
    let mut main = main_planned();
    let mut sub = recorded_sub(&mut main);
    let held = HeldPart {
        view: handle("view"),
        accepted: parts::taken(&main, &sub).unwrap().accepted,
    };
    let given = Facts {
        part: Some(held),
        ..facts()
    };
    let batch = json!([view("view", "specify")]);
    try_write_given(&mut sub, &batch, &context(&main_agent(), 30), &given).unwrap();
    move_to(&mut sub, "specify", "build", 32);
    sub
}

/// [`building`], its plan sent to the person.
fn planned() -> YardLog {
    let mut sub = building();
    let plan = gated("plan", "build", "plan-approved", "Build it.");
    send(&mut sub, &json!([plan, work("open")]), 33);
    sub
}

/// The return `back` refuses for `log`, which it leaves as it was.
fn refused(log: &YardLog, to: &str) -> Unreturned {
    let mut sent = log.clone();
    let refusal = back(&mut sent, &asked(to, 40), &facts()).unwrap_err();
    assert_eq!(&sent, log, "a refused return changed Yard Log");
    refusal
}

#[test]
fn a_sub_assembly_sent_back_to_order_or_specify_is_refused_saying_to_send_the_main_back() {
    let sub = started_sub(&main_planned());
    let refusal = refused(&sub, "order");
    assert_eq!(
        refusal,
        Unreturned::SubAssembly {
            to: StationId::parse("order").unwrap()
        }
    );
    assert!(refusal.to_string().contains(SEND_THE_MAIN), "{refusal}");
    let sub = building();
    for to in ["order", "specify"] {
        let refusal = refused(&sub, to).to_string();
        assert!(
            refusal.contains(&format!("not sent back to `{to}`")),
            "{refusal}"
        );
        assert!(refusal.contains(SEND_THE_MAIN), "{refusal}");
    }
}

#[test]
fn a_rejection_that_sends_a_sub_assembly_back_to_order_is_refused_and_records_nothing() {
    let sub = planned();
    let mut answered = sub.clone();
    let reply = rejection(
        sub.find(&handle("plan")).unwrap().key,
        Some("order"),
        Some("Rethink it."),
    );
    let who = person(Channel::Page, 34);
    let refusal = respond::answer_with(&mut answered, &[reply], &who, &facts()).unwrap_err();
    let Refused::Invalid { message, .. } = &refusal else {
        panic!("not refused as invalid: {refusal:?}");
    };
    assert!(message.contains(SEND_THE_MAIN), "{message}");
    assert_eq!(answered, sub, "a refused rejection changed Yard Log");
}

#[test]
fn a_return_to_specify_that_yard_client_makes_itself_is_not_refused() {
    let mut sub = building();
    let (_, revision) = back_by_yard(&mut sub, &asked("specify", 42), &facts()).unwrap();
    assert_eq!(at_station(&sub), "specify");
    assert_eq!(sub.root.revision, revision);
    let mut again = sub.clone();
    let refusal = back_by_yard(&mut again, &asked("order", 43), &facts()).unwrap_err();
    assert!(
        matches!(refusal, Unreturned::SubAssembly { .. }),
        "{refusal}"
    );
    assert_eq!(again, sub);
}

#[test]
fn an_issue_raised_in_a_sub_assembly_offers_qa_and_build_alone() {
    let line = Line::greenfield();
    let labels = |log: &YardLog| -> Vec<String> {
        (qa::options(log, &line).into_iter())
            .map(|choice| choice.label)
            .collect()
    };
    let titles = |ids: &[&str]| -> Vec<String> {
        (ids.iter())
            .map(|id| {
                line.station(&StationId::parse(id).unwrap())
                    .unwrap()
                    .1
                    .title
                    .clone()
            })
            .collect()
    };
    assert_eq!(labels(&building()), titles(&["qa", "build"]));
    assert_eq!(
        labels(&main_planned()),
        titles(&["qa", "build", "specify", "order"])
    );
}

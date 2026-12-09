//! An Assembly stays at its station while a block an agent sent waits on the person, so that it
//! leaves no question, issue or approval behind: a gate the person passes, or answers that send it
//! back, move it once no block waits any more; and meanwhile no stage of a later station is made
//! active and no return is made.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::actor::act::{Actor, Channel};
use yardlog::log::Given;
use yardlog::query;
use yardlog::record::keys::BlockKey;
use yardlog::write::back::{Back, Unreturned, back};
use yardlog::write::respond::{self, Reply};

use crate::assembly::cycles::planned;
use crate::assembly::{facts, faults, move_to, moving, pass, rejection, send, started, try_write};
use crate::common::{at, context, handle, main_agent, person};

fn station(log: &YardLog) -> &str {
    log.assembly().unwrap().current().unwrap().station.as_str()
}

fn key(log: &YardLog, id: &str) -> BlockKey {
    log.find(&handle(id)).unwrap().key
}

/// The question `id` of the stage `stage`, whose options are Top and Bottom.
fn question(id: &str, stage: &str) -> Value {
    json!({"id": id, "kind": "question", "stage": stage, "prompt": "Which shelf?",
           "header": "Shelf", "options": [{"label": "Top"}, {"label": "Bottom"}]})
}

/// The person's answer to the question `block`, choosing `label`.
fn answer(block: BlockKey, label: &str) -> Reply {
    Reply {
        block,
        given: Given::Answer {
            chosen: vec![label.to_owned()],
            words: None,
            notes: None,
        },
    }
}

/// The person gives `replies` together on the page at `seconds`.
fn reply(log: &mut YardLog, replies: &[Reply], seconds: u64) {
    respond::answer_with(log, replies, &person(Channel::Page, seconds), &facts()).unwrap();
}

/// An Assembly at QA where the summary and the issue that the shelf sags were sent apart, and
/// the person rejected the summary naming Build while the issue waits on them.
fn rejected_while_an_issue_waits() -> YardLog {
    let mut log = planned();
    move_to(&mut log, "build", "qa", 9);
    let summary = json!([{"id": "summary", "kind": "approval", "stage": "qa",
                          "title": "Summary", "markdown": "Every check passes."}]);
    send(&mut log, &summary, 10);
    let sag = json!([{"id": "sag", "kind": "question", "stage": "qa", "prompt": "The shelf sags.",
                      "header": "Issue", "issue": {"review": "The shelf sags."}}]);
    send(&mut log, &sag, 11);
    let summary = key(&log, "summary");
    let rejected = rejection(summary, Some("build"), Some("Redo the importer."));
    reply(&mut log, &[rejected], 12);
    log
}

#[test]
fn an_approval_passing_the_gate_that_ends_the_station_moves_the_assembly_on_once_no_block_waits() {
    let mut log = started();
    send(&mut log, &json!([question("q1", "order")]), 1);
    pass(&mut log, "order", "intent-agreed", 2);
    assert_eq!(station(&log), "order");
    let q1 = key(&log, "q1");
    reply(&mut log, &[answer(q1, "Top")], 4);
    assert_eq!(station(&log), "specify");
}

#[test]
fn an_issue_left_unanswered_when_a_rejection_names_an_earlier_station_goes_back_with_it_once_answered()
 {
    let mut log = rejected_while_an_issue_waits();
    assert_eq!(station(&log), "qa");
    assert_eq!(log.assembly().unwrap().returns.len(), 0);
    let sag = key(&log, "sag");
    reply(&mut log, &[answer(sag, "Build")], 13);
    assert_eq!(station(&log), "build");
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.returns.len(), 1, "{:?}", assembly.returns);
    let back = &assembly.returns[0];
    assert_eq!((back.from.as_str(), back.to.as_str()), ("qa", "build"));
    let summary = log.find(&handle("summary")).unwrap();
    assert_eq!(back.rejections, [summary.responses[0].key]);
    assert_eq!(back.issues, [sag]);
    assert_eq!(back.reason, "Redo the importer.\n\nThe shelf sags.");
}

#[test]
fn a_withdrawal_of_the_last_submission_that_waits_moves_the_assembly_by_the_person_s_return() {
    let mut log = rejected_while_an_issue_waits();
    let [waiting] = query::open_submissions(&log)[..] else {
        panic!("one submission waits");
    };
    respond::withdraw_with(&mut log, waiting, main_agent(), at(13), &facts()).unwrap();
    assert_eq!(station(&log), "build");
    let back = &log.assembly().unwrap().returns[0];
    assert_eq!(
        back.deed.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned(),
        }
    );
    assert_eq!(back.deed.recorder, Some(main_agent()));
    assert_eq!(back.deed.channel, Some(Channel::Page));
    assert!(back.issues.is_empty(), "{:?}", back.issues);
}

#[test]
fn making_active_a_stage_of_the_next_station_is_refused_while_a_question_waits_naming_it() {
    let mut log = planned();
    send(&mut log, &json!([question("q1", "build")]), 9);
    let revision = log.root.revision;
    let refusal = try_write(
        &mut log,
        &moving("build", "qa"),
        &context(&main_agent(), 10),
    )
    .unwrap_err();
    let faults = faults(&refusal);
    assert!(
        faults.iter().any(|(_, message)| message.contains("`q1`")),
        "{faults:?}"
    );
    assert_eq!(station(&log), "build");
    assert_eq!(log.root.revision, revision);
}

#[test]
fn sending_the_assembly_back_is_refused_while_a_block_waits_naming_it() {
    let mut log = planned();
    send(&mut log, &json!([question("q1", "build")]), 9);
    let revision = log.root.revision;
    let asked = Back {
        to: "specify".to_owned(),
        reason: "The spec is wrong.".to_owned(),
        at: at(10),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    };
    let refused = back(&mut log, &asked, &facts()).unwrap_err();
    assert!(matches!(refused, Unreturned::Waiting { .. }), "{refused:?}");
    assert!(refused.to_string().contains("`q1`"), "{refused}");
    assert_eq!(station(&log), "build");
    assert_eq!(log.root.revision, revision);
}

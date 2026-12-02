//! The person's answers and outcomes, and the changes of a submission's state.

use serde_json::json;
use yardlog::SubmissionKey;
use yardlog::actor::act::{Actor, Channel};
use yardlog::log::query::State;
use yardlog::log::{Given, Happened};
use yardlog::record::body::Verdict;
use yardlog::write::Context;
use yardlog::write::respond::{Refused, Reply};

use crate::common::{
    answer, at, context, handle, main_agent, other_session, person, planned, question, subagent,
    write,
};

fn sent(log: &mut yardlog::YardLog, batch: &serde_json::Value, seconds: u64) -> SubmissionKey {
    write(
        log,
        batch,
        &Context {
            send: true,
            ..context(&main_agent(), seconds)
        },
    )
    .submission
    .unwrap()
}

fn outcome(log: &yardlog::YardLog, id: &str, verdict: Verdict, reason: Option<&str>) -> Reply {
    Reply {
        block: log.find(&handle(id)).unwrap().key,
        given: Given::Outcome {
            verdict,
            reason: reason.map(str::to_owned),
        },
    }
}

#[test]
fn an_answer_records_the_person_its_act_and_its_channel() {
    let mut log = planned();
    sent(&mut log, &json!([question("q1")]), 2);
    let answered = answer(&mut log, "q1", "B", &person(Channel::Terminal, 3));
    assert_eq!(answered.revision, 3);
    let block = log.find(&handle("q1")).unwrap();
    let counted = log.counted(block).unwrap();
    assert_eq!(counted.channel, Channel::Terminal);
    assert_eq!(
        counted.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned()
        }
    );
    assert!(matches!(&counted.given, Given::Answer { chosen, .. } if chosen == &["B"]));
    assert_eq!(counted.key.key().version(), 7);
}

#[test]
fn a_submission_becomes_answered_once_its_last_open_block_is_answered() {
    let mut log = planned();
    let key = sent(
        &mut log,
        &json!([question("q1"), {"id": "a1", "kind": "approval", "stage": "design", "title": "A", "markdown": "OK?"}]),
        2,
    );
    answer(&mut log, "q1", "A", &person(Channel::Page, 3));
    assert_eq!(log.state_of(log.submission(key).unwrap()), State::Open);
    let reply = outcome(&log, "a1", Verdict::Approved, None);
    let answered =
        yardlog::write::respond::answer(&mut log, &[reply], &person(Channel::Page, 4)).unwrap();
    assert_eq!(answered.completed, [key]);
    let submission = log.submission(key).unwrap();
    assert_eq!(log.state_of(submission), State::Answered);
    assert_eq!(submission.changes.last().unwrap().what, Happened::Answered);
}

#[test]
fn a_later_answer_to_a_block_answered_elsewhere_is_refused_and_the_first_kept() {
    let mut log = planned();
    sent(&mut log, &json!([question("q1"), question("q2")]), 2);
    answer(&mut log, "q1", "A", &person(Channel::Terminal, 3));
    let keys = [handle("q1"), handle("q2")].map(|id| log.find(&id).unwrap().key);
    let replies = keys.map(|block| Reply {
        block,
        given: Given::Answer {
            chosen: vec!["B".to_owned()],
            words: None,
            notes: None,
        },
    });
    let answered =
        yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 4)).unwrap();
    assert_eq!(answered.elsewhere, [(keys[0], Channel::Terminal)]);
    assert_eq!(answered.recorded, [keys[1]]);
    let first = log.find(&handle("q1")).unwrap();
    assert_eq!(first.responses.len(), 1);
    assert!(
        matches!(&log.counted(first).unwrap().given, Given::Answer { chosen, .. } if chosen == &["A"])
    );
}

#[test]
fn an_answer_must_fit_its_question() {
    let mut log = planned();
    sent(&mut log, &json!([question("q1")]), 2);
    let block = log.find(&handle("q1")).unwrap().key;
    let given = |chosen: &[&str], words: Option<&str>| Reply {
        block,
        given: Given::Answer {
            chosen: chosen.iter().map(|label| (*label).to_owned()).collect(),
            words: words.map(str::to_owned),
            notes: None,
        },
    };
    for reply in [
        given(&["C"], None),
        given(&["A", "B"], None),
        given(&[], None),
    ] {
        let refused =
            yardlog::write::respond::answer(&mut log, &[reply], &person(Channel::Page, 3))
                .unwrap_err();
        assert!(matches!(refused, Refused::Invalid { .. }), "{refused:?}");
    }
    assert_eq!(log.find(&handle("q1")).unwrap().responses, []);
}

#[test]
fn every_question_takes_the_person_s_own_words_whatever_its_own_words_field() {
    let mut log = planned();
    let mut several = question("q2");
    several["multiple"] = json!(true);
    sent(&mut log, &json!([question("q1"), several]), 2);
    let reply = |id: &str, chosen: &[&str], words: &str| Reply {
        block: log.find(&handle(id)).unwrap().key,
        given: Given::Answer {
            chosen: chosen.iter().map(|label| (*label).to_owned()).collect(),
            words: Some(words.to_owned()),
            notes: None,
        },
    };
    let replies = [reply("q1", &[], "mine"), reply("q2", &["A", "B"], "and C")];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    let given = |id: &str| {
        log.counted(log.find(&handle(id)).unwrap())
            .unwrap()
            .given
            .clone()
    };
    assert!(
        matches!(given("q1"), Given::Answer { chosen, words: Some(words), .. } if chosen.is_empty() && words == "mine")
    );
    assert!(
        matches!(given("q2"), Given::Answer { chosen, words: Some(words), .. } if chosen == ["A", "B"] && words == "and C")
    );
}

#[test]
fn a_rejection_carries_the_person_s_reason() {
    let mut log = planned();
    sent(
        &mut log,
        &json!([{"id": "a1", "kind": "approval", "stage": "design", "title": "A", "markdown": "OK?"}]),
        2,
    );
    let replies = [outcome(&log, "a1", Verdict::Rejected, None)];
    let refused =
        yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap_err();
    assert!(matches!(refused, Refused::Invalid { .. }));
    let replies = [outcome(&log, "a1", Verdict::Rejected, Some("Too broad."))];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
}

#[test]
fn a_rejection_in_the_terminal_may_leave_the_reason_out() {
    let mut log = planned();
    let key = sent(
        &mut log,
        &json!([{"id": "p1", "kind": "plan", "stage": "design", "title": "P", "markdown": "Do it.", "planMode": true}]),
        2,
    );
    let replies = [outcome(&log, "p1", Verdict::Rejected, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Terminal, 3)).unwrap();
    let counted = log.counted(log.find(&handle("p1")).unwrap()).unwrap();
    assert!(matches!(
        counted.given,
        Given::Outcome {
            verdict: Verdict::Rejected,
            reason: None
        }
    ));
    assert_eq!(log.state_of(log.submission(key).unwrap()), State::Answered);
}

#[test]
fn a_plan_whose_pre_approval_changes_after_its_outcome_has_none_until_decided_again() {
    let mut log = planned();
    let plan = |title: &str, preapproves: bool| json!([{"id": "p1", "kind": "plan", "stage": "design", "title": title, "markdown": "Do it.", "preapprovesSpecEdits": preapproves}]);
    sent(&mut log, &plan("P", false), 2);
    let replies = [outcome(&log, "p1", Verdict::Approved, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    write(
        &mut log,
        &plan("Renamed", false),
        &context(&main_agent(), 4),
    );
    assert!(
        log.counted(log.find(&handle("p1")).unwrap()).is_some(),
        "a change of neither the Markdown nor the pre-approval keeps the outcome"
    );
    write(&mut log, &plan("Renamed", true), &context(&main_agent(), 5));
    assert!(log.counted(log.find(&handle("p1")).unwrap()).is_none());
}

#[test]
fn a_plan_rewritten_after_its_outcome_has_none_until_decided_again() {
    let mut log = planned();
    let plan = |markdown: &str| json!([{"id": "p1", "kind": "plan", "stage": "design", "title": "P", "markdown": markdown, "planMode": true}]);
    sent(&mut log, &plan("First."), 2);
    let replies = [outcome(&log, "p1", Verdict::Approved, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    assert!(log.counted(log.find(&handle("p1")).unwrap()).is_some());
    write(&mut log, &plan("Second."), &context(&main_agent(), 4));
    assert!(log.counted(log.find(&handle("p1")).unwrap()).is_none());
    let replies = [outcome(&log, "p1", Verdict::Approved, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Terminal, 5)).unwrap();
    assert_eq!(
        log.counted(log.find(&handle("p1")).unwrap())
            .unwrap()
            .channel,
        Channel::Terminal
    );
}

#[test]
fn a_rewritten_plan_sent_again_waits_for_a_new_outcome() {
    let mut log = planned();
    let plan = |markdown: &str| json!([{"id": "p1", "kind": "plan", "stage": "design", "title": "P", "markdown": markdown, "planMode": true}]);
    sent(&mut log, &plan("First."), 2);
    let replies = [outcome(&log, "p1", Verdict::Rejected, Some("Too wide."))];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    let again = sent(&mut log, &plan("Second."), 4);
    let state = |log: &yardlog::YardLog| log.state_of(log.submission(again).unwrap());
    assert_eq!(state(&log), State::Open);
    let replies = [outcome(&log, "p1", Verdict::Approved, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 5)).unwrap();
    assert_eq!(state(&log), State::Answered);
}

#[test]
fn a_rejected_approval_sent_again_waits_for_a_new_outcome() {
    let mut log = planned();
    let approval = |markdown: &str| json!([{"id": "a1", "kind": "approval", "stage": "design", "title": "A", "markdown": markdown}]);
    sent(&mut log, &approval("First."), 2);
    let replies = [outcome(&log, "a1", Verdict::Rejected, Some("Too wide."))];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    let again = sent(&mut log, &approval("Second."), 4);
    let state = |log: &yardlog::YardLog| log.state_of(log.submission(again).unwrap());
    assert_eq!(state(&log), State::Open);
    assert!(log.counted(log.find(&handle("a1")).unwrap()).is_none());
    let replies = [outcome(&log, "a1", Verdict::Approved, None)];
    let answered =
        yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Terminal, 5)).unwrap();
    assert_eq!(answered.recorded, [log.find(&handle("a1")).unwrap().key]);
    assert_eq!(state(&log), State::Answered);
    let counted = log.counted(log.find(&handle("a1")).unwrap()).unwrap();
    assert!(matches!(
        counted.given,
        Given::Outcome {
            verdict: Verdict::Approved,
            ..
        }
    ));
}

#[test]
fn an_answered_question_sent_again_waits_for_a_new_answer() {
    let mut log = planned();
    sent(&mut log, &json!([question("q1")]), 2);
    answer(&mut log, "q1", "A", &person(Channel::Page, 3));
    let again = sent(&mut log, &json!([question("q1")]), 4);
    assert_eq!(log.state_of(log.submission(again).unwrap()), State::Open);
    answer(&mut log, "q1", "B", &person(Channel::Page, 5));
    let block = log.find(&handle("q1")).unwrap();
    assert!(
        matches!(&log.counted(block).unwrap().given, Given::Answer { chosen, .. } if chosen == &["B"])
    );
}

#[test]
fn a_decided_plan_sent_again_unchanged_waits_for_a_new_outcome() {
    let mut log = planned();
    let plan = json!([{"id": "p1", "kind": "plan", "stage": "design", "title": "P", "markdown": "Same.", "planMode": true}]);
    sent(&mut log, &plan, 2);
    let replies = [outcome(&log, "p1", Verdict::Approved, None)];
    yardlog::write::respond::answer(&mut log, &replies, &person(Channel::Page, 3)).unwrap();
    let again = sent(&mut log, &plan, 4);
    assert_eq!(log.state_of(log.submission(again).unwrap()), State::Open);
    assert!(log.counted(log.find(&handle("p1")).unwrap()).is_none());
}

#[test]
fn a_withdrawn_submission_stays_withdrawn_and_keeps_its_earlier_answers() {
    let mut log = planned();
    let key = sent(&mut log, &json!([question("q1"), question("q2")]), 2);
    answer(&mut log, "q1", "A", &person(Channel::Page, 3));
    yardlog::write::respond::withdraw(&mut log, key, subagent(), at(4)).unwrap();
    answer(&mut log, "q2", "A", &person(Channel::Page, 5));
    let submission = log.submission(key).unwrap();
    assert_eq!(log.state_of(submission), State::Withdrawn);
    let change = submission
        .changes
        .iter()
        .find(|c| c.what == Happened::Withdrawn)
        .unwrap();
    assert_eq!(
        (change.act.at, change.act.actor.clone()),
        (at(4), Actor::Agent(subagent()))
    );
    assert_eq!(log.find(&handle("q1")).unwrap().responses.len(), 1);
}

#[test]
fn withdrawing_a_submission_that_is_not_open_is_refused_with_its_state() {
    let mut log = planned();
    let key = sent(&mut log, &json!([question("q1")]), 2);
    answer(&mut log, "q1", "A", &person(Channel::Page, 3));
    let before = log.clone();
    let refused =
        yardlog::write::respond::withdraw(&mut log, key, main_agent(), at(4)).unwrap_err();
    assert_eq!(
        refused,
        Refused::NotOpen {
            submission: key,
            state: State::Answered
        }
    );
    assert_eq!(log, before);
}

#[test]
fn closing_withdraws_every_open_submission_and_refuses_answers_after() {
    let mut log = planned();
    let key = sent(&mut log, &json!([question("q1")]), 2);
    yardlog::write::respond::close(&mut log, main_agent(), at(3)).unwrap();
    assert_eq!(log.root.closed.as_ref().unwrap().at, at(3));
    assert_eq!(log.state_of(log.submission(key).unwrap()), State::Withdrawn);
    let block = log.find(&handle("q1")).unwrap().key;
    let reply = Reply {
        block,
        given: Given::Answer {
            chosen: vec!["A".to_owned()],
            words: None,
            notes: None,
        },
    };
    assert_eq!(
        yardlog::write::respond::answer(&mut log, &[reply], &person(Channel::Terminal, 4))
            .unwrap_err(),
        Refused::Closed
    );
}

#[test]
fn a_main_agent_of_another_session_takes_up_an_open_submission() {
    let mut log = planned();
    let key = sent(&mut log, &json!([question("q1")]), 2);
    assert_eq!(
        yardlog::write::respond::take_up(&mut log, key, subagent(), at(3)).unwrap_err(),
        Refused::NotMain
    );
    yardlog::write::respond::take_up(&mut log, key, other_session(), at(4)).unwrap();
    let submission = log.submission(key).unwrap();
    assert_eq!(submission.sender(), &Actor::Agent(other_session()));
    assert!(
        submission
            .changes
            .iter()
            .any(|c| c.what == Happened::TakenUp && c.act.at == at(4))
    );
}

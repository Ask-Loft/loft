//! Where an agent stands by Yard Log as it stood at an earlier moment, held to the copy a test kept then.

use serde_json::{Value, json};
use yardlog::actor::act::Actor;
use yardlog::assembly::standing::placement;
use yardlog::session::past::{as_of, stood_until};
use yardlog::write::back::{Back, back};
use yardlog::write::settle;
use yardlog::{Channel, SubmissionKey, YardLog, query, stages};

use crate::assembly::{facts, gated, move_to, pass, send, started};
use crate::common::{at, context, main_agent, opened, write};

fn stage(id: &str, status: &str) -> Value {
    json!({"id": id, "kind": "stage", "title": id, "goal": "Done", "status": status})
}

fn task(id: &str, state: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": "one", "title": id, "state": state})
}

/// Holds where the main agent stands by `now` as of `second` to where it stood by `then`, a copy kept at that
/// second, and to where it doesn't stand any more.
fn stood(now: &YardLog, then: &YardLog, second: u64) {
    let agent = main_agent();
    let stands = |log: &YardLog| {
        (
            stages::working_stage(log, &agent, None),
            placement::place(log, &agent, None),
            query::open_submissions(log),
        )
    };
    let past = as_of(now, at(second)).unwrap();
    assert_eq!(stands(&past), stands(then), "{second}");
    assert_ne!(stands(&past), stands(now), "{second}");
}

#[test]
fn an_agent_stands_as_of_a_moment_where_it_stood_then_whatever_was_written_since() {
    let mut log = opened();
    let mut kept = Vec::new();
    for (second, batch) in [
        (1, json!([stage("one", "active"), task("a", "active")])),
        (2, json!([task("a", "done"), stage("one", "done")])),
        (4, json!([stage("two", "active")])),
        (5, json!([stage("two", "done"), stage("three", "active")])),
    ] {
        write(&mut log, &batch, &context(&main_agent(), second));
        kept.push((second, log.clone()));
    }
    for (second, then) in &kept[..3] {
        stood(&log, then, *second);
    }
    // Between two writes it is as the first of them left it.
    stood(&log, &kept[1].1, 3);
}

#[test]
fn an_agent_of_an_assembly_stands_in_the_cycle_the_task_and_the_open_round_it_stood_in() {
    let mut log = started();
    let mut kept = vec![(0, log.clone())];
    send(
        &mut log,
        &json!([gated("intent", "order", "intent-agreed", "Shelves.")]),
        1,
    );
    kept.push((1, log.clone()));
    crate::assembly::decide(
        &mut log,
        "intent",
        yardlog::record::body::Verdict::Approved,
        2,
        &facts(),
    );
    kept.push((2, log.clone()));
    move_to(&mut log, "order", "specify", 3);
    let mut work = task("a", "active");
    work["stage"] = json!("specify");
    crate::assembly::write(&mut log, &json!([work]), &context(&main_agent(), 4));
    kept.push((4, log.clone()));
    work["state"] = json!("done");
    crate::assembly::write(&mut log, &json!([work]), &context(&main_agent(), 5));
    pass(&mut log, "specify", "spec-approved", 6);
    for (second, then) in &kept {
        stood(&log, then, *second);
    }
}

#[test]
fn a_return_made_since_opens_no_round_of_a_gate_that_had_passed() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    move_to(&mut log, "order", "specify", 3);
    pass(&mut log, "specify", "spec-approved", 4);
    move_to(&mut log, "specify", "build", 6);
    pass(&mut log, "build", "plan-approved", 7);
    let then = log.clone();
    let returned = Back {
        to: "specify".to_owned(),
        reason: "The spec is wrong.".to_owned(),
        at: at(9),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: None,
    };
    back(&mut log, &returned, &facts()).unwrap();
    stood(&log, &then, 8);
}

#[test]
fn the_moments_between_two_changes_are_one_and_after_the_last_there_is_none() {
    let mut log = opened();
    for (second, status) in [(2, "active"), (5, "done")] {
        let batch = json!([stage("one", status)]);
        write(&mut log, &batch, &context(&main_agent(), second));
    }
    for (second, until) in [
        (0, Some(1)),
        (2, Some(4)),
        (4, Some(4)),
        (5, None),
        (9, None),
    ] {
        assert_eq!(stood_until(&log, at(second)), until.map(at), "{second}");
    }
    // The moments before the first change, the one that opened Yard Log, are one too.
    log.root.acts.retain(|act| act.at >= at(2));
    assert_eq!(stood_until(&log, at(0)), Some(at(1)));
}

#[test]
fn before_yard_log_was_opened_no_agent_stood_anywhere() {
    let mut log = opened();
    log.root.opened.at = at(5);
    let agent = main_agent();
    let batch = json!([stage("one", "active"), task("a", "active")]);
    write(&mut log, &batch, &context(&agent, 5));
    assert!(stages::working_stage(&log, &agent, None).is_some());
    let past = as_of(&log, at(4)).unwrap();
    assert_eq!(stages::working_stage(&past, &agent, None), None);
    assert_eq!(placement::place(&past, &agent, None), None);
    assert_eq!(query::open_submissions(&past), [] as [SubmissionKey; 0]);
}

#[test]
fn there_is_no_telling_across_a_merge() {
    let mut log = opened();
    let batch = json!([stage("one", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 2));
    assert!(as_of(&log, at(1)).is_some());
    // What a merge brings has times of its own, earlier than when it came.
    log.root.unsettled_since = Some(1);
    assert!(as_of(&log, at(4)).is_none(), "a merge that is not settled");
    settle::settle(&mut log, at(6), Actor::Agent(main_agent())).unwrap();
    assert_eq!(log.root.settlings.len(), 1);
    assert!(as_of(&log, at(4)).is_none(), "a merge settled since");
    assert!(as_of(&log, at(6)).is_some(), "a merge settled by then");
}

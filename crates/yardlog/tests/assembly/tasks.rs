//! An Assembly's tasks: each agent works through them one at a time, so making a task active
//! while another task of the same agent is active is refused, naming that task; a subagent and
//! its main agent each work their own.

use serde_json::{Value, json};

use super::{faults, started, try_write, write};
use crate::common::{context, main_agent, planned, subagent};

/// The task `id` at Order in the state `state`.
fn task(id: &str, state: &str) -> Value {
    json!({"id": id, "kind": "task", "stage": "order", "title": id, "state": state})
}

#[test]
fn an_agent_making_a_second_task_active_is_refused_naming_its_active_task() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let revision = log.root.revision;
    let refusal = try_write(
        &mut log,
        &json!([task("t2", "active")]),
        &context(&main_agent(), 6),
    )
    .unwrap_err();
    let faults = faults(&refusal);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].0, "state");
    assert!(faults[0].1.contains("`t1`"), "{}", faults[0].1);
    assert_eq!(log.root.revision, revision, "nothing is written");
}

#[test]
fn two_tasks_made_active_for_one_agent_in_one_batch_are_refused() {
    let mut log = started();
    let batch = json!([task("t1", "active"), task("t2", "active")]);
    let refusal = try_write(&mut log, &batch, &context(&main_agent(), 5)).unwrap_err();
    assert!(
        faults(&refusal)
            .iter()
            .any(|(field, message)| field == "state" && message.contains("`t1`")),
        "{refusal:?}"
    );
}

#[test]
fn a_task_made_done_in_the_same_batch_frees_its_agent_for_the_next() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let batch = json!([task("t1", "done"), task("t2", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 6));
}

#[test]
fn a_subagent_s_active_task_holds_back_neither_its_main_agent_nor_the_main_agent_s_a_subagent() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&subagent(), 5),
    );
    write(
        &mut log,
        &json!([task("t2", "active")]),
        &context(&main_agent(), 6),
    );
    let refusal = try_write(
        &mut log,
        &json!([task("t3", "active")]),
        &context(&subagent(), 7),
    )
    .unwrap_err();
    assert!(
        faults(&refusal)
            .iter()
            .any(|(_, message)| message.contains("`t1`")),
        "the subagent's own task holds it back: {refusal:?}"
    );
    let batch = json!([task("t1", "done"), task("t3", "active")]);
    write(&mut log, &batch, &context(&subagent(), 8));
}

#[test]
fn a_task_assigned_to_a_subagent_is_the_subagent_s_to_work() {
    let mut log = started();
    write(
        &mut log,
        &json!([task("t1", "active")]),
        &context(&main_agent(), 5),
    );
    let who = subagent();
    let sub = who.subagent.clone().unwrap();
    let mut delegated = task("t2", "active");
    delegated["assignee"] = json!({
        "host": who.host, "session": who.session, "agent": sub.id, "agentType": sub.kind
    });
    write(&mut log, &json!([delegated]), &context(&main_agent(), 6));
}

#[test]
fn a_plain_yard_log_keeps_more_than_one_task_active_for_an_agent() {
    let mut log = planned();
    let batch = json!([
        {"id": "t1", "kind": "task", "stage": "design", "title": "t1", "state": "active"},
        {"id": "t2", "kind": "task", "stage": "design", "title": "t2", "state": "active"}
    ]);
    write(&mut log, &batch, &context(&main_agent(), 5));
}

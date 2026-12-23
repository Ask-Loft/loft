//! An Assembly's tasks: each agent works through them one at a time, so making a task active
//! while another task of the same agent is active is refused, naming that task; a subagent and
//! its main agent each work their own. A change of one task is held to the rules of a batch.

use serde_json::{Value, json};
use yardlog::assembly::placement::place;
use yardlog::record::body::{Body, Task, TaskState};
use yardlog::write::Refusal;
use yardlog::write::task_change::{TaskChange, TaskPatch, change_task};
use yardlog::{Agent, YardLog};

use super::cycles::planned as assembled;
use super::{facts, faults, started, try_write, write};
use crate::common::{context, handle, main_agent, planned, subagent};

/// The task `id` at Intent in the state `state`.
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
fn an_active_task_with_no_assignee_stays_the_work_of_the_agent_that_made_it_active() {
    let mut log = started();
    let write_by = |log: &mut YardLog, agent: &Agent, batch: &[Value], seconds| {
        write(log, &json!(batch), &context(agent, seconds));
    };
    write_by(&mut log, &subagent(), &[task("t1", "active")], 5);
    // The main agent writes the subagent's task again as it takes up one of its own.
    let batch = [task("t1", "active"), task("t2", "active")];
    write_by(&mut log, &main_agent(), &batch, 6);
    let works = |log: &YardLog, agent: &Agent| place(log, agent, None).unwrap().task;
    let key = |log: &YardLog, id: &str| Some(log.find(&handle(id)).unwrap().key.to_string());
    assert_eq!(works(&log, &subagent()), key(&log, "t1"));
    assert_eq!(works(&log, &main_agent()), key(&log, "t2"));
    let third = json!([task("t3", "active")]);
    let refusal = try_write(&mut log, &third, &context(&subagent(), 7)).unwrap_err();
    assert!(faults(&refusal)[0].1.contains("`t1`"), "{refusal:?}");
    write_by(&mut log, &main_agent(), &[task("t2", "done")], 8);
    write_by(&mut log, &main_agent(), &[task("t3", "active")], 9);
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
fn a_request_lies_in_the_task_it_names_though_done_and_in_its_agent_s_active_one_where_it_names_none()
 {
    let mut log = started();
    let assigned = |id: &str, state: &str| {
        let who = subagent();
        let sub = who.subagent.unwrap();
        let mut task = task(id, state);
        task["assignee"] = json!({
            "host": who.host, "session": who.session, "agent": sub.id, "agentType": sub.kind
        });
        task
    };
    let batch = json!([assigned("read", "done"), assigned("next", "active")]);
    write(&mut log, &batch, &context(&main_agent(), 5));
    let lies = |named: Option<&str>| place(&log, &subagent(), named).unwrap().task;
    let key = |id: &str| Some(log.find(&handle(id)).unwrap().key.to_string());
    assert_eq!(lies(Some("read")), key("read"));
    assert_eq!(lies(None), key("next"));
}

/// Changes the plan's task `work` by `patch`, with the facts a write to the Assembly is given.
fn change(log: &mut YardLog, patch: &TaskPatch, seconds: u64) -> Result<TaskChange, Refusal> {
    change_task(
        log,
        &handle("work"),
        patch,
        &context(&main_agent(), seconds),
        &facts(),
    )
}

fn work(log: &YardLog) -> Task {
    match &log.find(&handle("work")).unwrap().current().body {
        Body::Task(task) => task.clone(),
        other => panic!("not a task: {other:?}"),
    }
}

#[test]
fn a_task_made_done_by_a_change_of_the_task_records_the_branch_s_head_as_a_batch_does() {
    let mut log = assembled();
    let done = TaskPatch {
        state: Some(TaskState::Done),
        ..TaskPatch::default()
    };
    change(&mut log, &done, 9).unwrap();
    assert_eq!(work(&log).commit.as_deref(), Some("c1"));
}

#[test]
fn a_change_that_drops_a_task_of_an_assembly_is_refused_without_its_reason() {
    let mut log = assembled();
    let before = log.clone();
    let mut dropped = TaskPatch {
        state: Some(TaskState::Dropped),
        ..TaskPatch::default()
    };
    let refusal = change(&mut log, &dropped, 9).unwrap_err();
    assert_eq!(faults(&refusal)[0].0, "reason", "{refusal:?}");
    assert_eq!(log, before);
    dropped.reason = Some("Bought one.".to_owned());
    change(&mut log, &dropped, 9).unwrap();
    assert_eq!(work(&log).reason.as_deref(), Some("Bought one."));
}

#[test]
fn a_task_of_the_plan_dropped_from_the_agent_s_own_list_stays_as_it_was() {
    let mut log = assembled();
    let before = log.clone();
    let dropped = TaskPatch {
        state: Some(TaskState::Dropped),
        mirror: true,
        ..TaskPatch::default()
    };
    let change = change(&mut log, &dropped, 9).unwrap();
    assert!(matches!(change, TaskChange::Unchanged), "{change:?}");
    assert_eq!(log, before);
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

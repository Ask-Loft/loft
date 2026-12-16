//! Who may assign a task and move its work on: the stage's owner, the task's assignee, or an
//! agent claiming an unassigned, unfinished task for itself. An agent of an Assembly works one
//! task at a time.

use crate::input::{Fault, Input, Request};
use crate::record::body::{Body, Status, Task, TaskState};
use crate::record::keys::Handle;
use crate::write::Context;
use crate::{Agent, YardLog, query};

pub(super) fn faults(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    context: &Context,
) -> Vec<Fault> {
    let Request::Task { task: next, .. } = &input.request else {
        return vec![];
    };
    let mut faults: Vec<Fault> = busy(log, inputs, input, context).into_iter().collect();
    faults.extend(moved_on(log, inputs, input, next, context));
    faults
}

/// The agent that works the task `id` once `writer` writes it active as `task`: its assignee;
/// else the one that made it active, where Yard Log holds it active with no assignee; else the
/// writer.
fn worker(log: &YardLog, id: &Handle, task: &Task, writer: &Agent) -> Agent {
    let held = || {
        let block = log.find(id)?;
        matches!(&block.current().body, Body::Task(task) if task.assignee.is_none())
            .then(|| query::worker(block))
            .flatten()
    };
    (task.assignee.clone())
        .or_else(held)
        .unwrap_or_else(|| writer.clone())
}

/// Where `input` makes a task of an Assembly active, the fault naming another task active for the
/// same agent, as Yard Log holds it or as the batch leaves it. A subagent and its main agent are
/// two agents, each working its own task.
fn busy(log: &YardLog, inputs: &[Input], input: &Input, context: &Context) -> Option<Fault> {
    let Request::Task { task: next, .. } = &input.request else {
        return None;
    };
    let was_active = log
        .find(&input.id)
        .is_some_and(|block| matches!(&block.current().body, Body::Task(task) if task.state == TaskState::Active));
    if log.assembly().is_none() || next.state != TaskState::Active || was_active {
        return None;
    }
    let mine = worker(log, &input.id, next, &context.agent);
    let batch = (inputs.iter())
        .filter(|other| other.id != input.id)
        .filter_map(|other| match &other.request {
            Request::Task { task, .. } if task.state == TaskState::Active => {
                Some((&other.id, worker(log, &other.id, task, &context.agent)))
            }
            _ => None,
        });
    let held = (log.blocks())
        .filter(|block| inputs.iter().all(|other| other.id != block.id))
        .filter_map(|block| Some((&block.id, query::worker(block)?)));
    let (other, _) = (batch.chain(held)).find(|(_, worker)| log.lineage.same(worker, &mine))?;
    Some(Fault::at(
        input,
        "state",
        format!(
            "`{other}` is already active for this agent; an agent works one task at a time, so \
             make `{other}` done or dropped first"
        ),
    ))
}

/// Who may assign the task `next` that `input` writes and move its work on.
fn moved_on(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    next: &Task,
    context: &Context,
) -> Vec<Fault> {
    let Some(stage) = input.stage.as_ref() else {
        return vec![];
    };
    let held = log.stages.iter().find(|file| file.stage.id == *stage);
    // Making a stage active in the same write makes its writer the owner only of a stage no
    // other agent owns now.
    let owned_by_another = held.is_some_and(|file| {
        query::is_active(&file.stage)
            && query::owner(&file.stage)
                .is_some_and(|owner| !log.lineage.same(owner, &context.agent))
    });
    let activated = inputs.iter().any(|input| {
        input.id == *stage
            && matches!(&input.request, Request::Stage(body) if body.status == Status::Active)
    });
    let owner = held
        .and_then(|file| query::owner(&file.stage))
        .is_some_and(|owner| log.lineage.same(owner, &context.agent))
        || (activated && !owned_by_another);
    let previous = log.find(&input.id);
    let before = previous.and_then(|block| {
        if let Body::Task(task) = &block.current().body {
            Some(task)
        } else {
            None
        }
    });
    let assigned = before
        .and_then(|task| task.assignee.as_ref())
        .is_some_and(|agent| log.lineage.same(agent, &context.agent));
    let claim = before.is_none_or(|task| task.assignee.is_none() && task.state.is_unfinished())
        && next
            .assignee
            .as_ref()
            .is_some_and(|agent| log.lineage.same(agent, &context.agent));
    let authorized = owner || assigned || claim;
    let mut faults = vec![];
    if !authorized
        && !log.lineage.same_or_none(
            before.and_then(|task| task.assignee.as_ref()),
            next.assignee.as_ref(),
        )
    {
        faults.push(Fault::at(input, "assignee", "only the stage owner or current assignee can reassign; claim an unassigned unfinished task only for yourself"));
    }
    let protected = previous.is_some_and(|block| {
        block
            .versions
            .iter()
            .any(|version| matches!(&version.body, Body::Task(task) if task.assignee.is_some()))
    });
    if !authorized && protected && before.is_some_and(|task| task.state != next.state) {
        faults.push(Fault::at(input, "state", "only the current assignee or stage owner can change this delegated task's execution state"));
    }
    faults
}

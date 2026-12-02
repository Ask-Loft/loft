//! Who may assign a task and move its work on: the stage's owner, the task's assignee, or an
//! agent claiming an unassigned, unfinished task for itself.

use super::{Context, fault};
use crate::YardLog;
use crate::input::{Fault, Input, Request};
use crate::log::delegation::{same, unfinished};
use crate::record::body::{Body, Status};

pub(crate) fn faults(
    log: &YardLog,
    inputs: &[Input],
    input: &Input,
    context: &Context,
) -> Vec<Fault> {
    let Request::Task(next) = &input.request else {
        return vec![];
    };
    let Some(stage) = input.stage.as_ref() else {
        return vec![];
    };
    let held = log.stages.iter().find(|file| file.stage.id == *stage);
    // Making a stage active in the same write makes its writer the owner only of a stage no
    // other agent owns now.
    let owned_by_another = held.is_some_and(|file| {
        file.stage.is_active()
            && file
                .stage
                .owner()
                .is_some_and(|owner| !log.lineage.same(owner, &context.agent))
    });
    let activated = inputs.iter().any(|input| {
        input.id == *stage
            && matches!(&input.request, Request::Stage(body) if body.status == Status::Active)
    });
    let owner = held
        .and_then(|file| file.stage.owner())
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
    let claim = before.is_none_or(|task| task.assignee.is_none() && unfinished(task.state))
        && next
            .assignee
            .as_ref()
            .is_some_and(|agent| log.lineage.same(agent, &context.agent));
    let authorized = owner || assigned || claim;
    let mut faults = vec![];
    if !authorized
        && !same(
            &log.lineage,
            before.and_then(|task| task.assignee.as_ref()),
            next.assignee.as_ref(),
        )
    {
        faults.push(fault(input, "assignee", "only the stage owner or current assignee can reassign; claim an unassigned unfinished task only for yourself"));
    }
    let protected = previous.is_some_and(|block| {
        block
            .versions
            .iter()
            .any(|version| matches!(&version.body, Body::Task(task) if task.assignee.is_some()))
    });
    if !authorized && protected && before.is_some_and(|task| task.state != next.state) {
        faults.push(fault(input, "state", "only the current assignee or stage owner can change this delegated task's execution state"));
    }
    faults
}

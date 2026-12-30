//! The rules a batch is held to by an Assembly's base (the Feature "Follow the base"): a base-move
//! question is an Assembly's and names a commit its base holds, by any name git resolves to that
//! commit, which the question keeps by its full id; while a move the branch lacks touches an
//! Assembly at Specify, QA or Ship and waits on the person, no block that serves a gate is sent;
//! and while a rebase that brought a change to a spec node the Assembly holds to waits on them, no
//! block that serves a gate is sent and no task is made active.

use crate::assembly::Facts;
use crate::assembly::base_move::{move_waits, rebase_waits};
use crate::assembly::gates::served;
use crate::input::{Fault, Input, Request};
use crate::log::YardLog;
use crate::record::body::{Body, TaskState};
use crate::write::Context;

/// The fault of a base-move question that `input` writes to `log`: one of a plain Yard Log, or
/// one that names a commit the base, as git last fetched it, does not hold.
pub(super) fn asked(log: &YardLog, input: &Input, facts: &Facts) -> Option<Fault> {
    let Request::Question {
        base_move: Some(commit),
        ..
    } = &input.request
    else {
        return None;
    };
    if log.assembly().is_none() {
        return Some(Fault::at(
            input,
            "baseMove",
            "only a question of an Assembly asks about a move of its base",
        ));
    }
    let on_base = (facts.base.asked.get(commit)).is_some_and(|asked| asked.on_base);
    (!on_base).then(|| {
        Fault::at(
            input,
            "baseMove",
            format!(
                "names `{commit}`, which git resolves to no commit that the base `{}` holds as git \
                 last fetched it: name the commit of the base whose move the question asks about",
                log.root.base
            ),
        )
    })
}

/// The faults of a batch held back by the base of the Assembly it brings from `before` to `next`:
/// each block it sends that serves a gate while a move or a rebase waits on the person, and each
/// task it makes active while a rebase waits on them.
pub(super) fn held(
    (before, next): (&YardLog, &YardLog),
    inputs: &[Input],
    context: &Context,
    facts: &Facts,
) -> Vec<Fault> {
    if next.assembly().is_none() {
        return Vec::new();
    }
    let gated: Vec<&Input> = (inputs.iter())
        .filter(|input| context.send && next.find(&input.id).and_then(served).is_some())
        .collect();
    let mut faults = Vec::new();
    if let Some(waits) = move_waits(next, &facts.base) {
        faults.extend(
            (gated.iter()).map(|input| Fault::at(input, "gate", format!("{waits}; then send it"))),
        );
    }
    if let Some(waits) = rebase_waits(next, &facts.base) {
        faults.extend(
            (gated.iter()).map(|input| Fault::at(input, "gate", format!("{waits}; then send it"))),
        );
        faults.extend(activated(before, inputs).map(|input| {
            Fault::at(
                input,
                "state",
                format!("{waits}; then make the task active"),
            )
        }));
    }
    faults
}

/// The tasks of `inputs` made active that `before` does not hold active.
fn activated<'a>(before: &YardLog, inputs: &'a [Input]) -> impl Iterator<Item = &'a Input> {
    inputs.iter().filter(move |input| {
        let Request::Task { task, .. } = &input.request else {
            return false;
        };
        let was_active = before.find(&input.id).is_some_and(|block| {
            matches!(&block.current().body, Body::Task(held) if held.state == TaskState::Active)
        });
        task.state == TaskState::Active && !was_active
    })
}

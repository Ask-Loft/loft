//! Completing the body of a block of an Assembly from what Yard Log and the caller know: a block
//! written again keeps what it leaves out, which is a stage's station and checks, the gate an
//! approval or a plan serves, the parts of an intent and of an answer, a task's type, the spec
//! nodes a task serves or a decision bears on, and why a task was dropped; an issue and the issue a
//! task closes are named by key; an issue's options are QA and each station before it; a base-move
//! question keeps what its move touched and holds the options `loft` gives it, as a gap does, which
//! names its sub-assembly and nodes in full; a task made done records the branch's head; and a
//! decision records which agent or person took it.

use std::collections::BTreeMap;

use super::{Context, Facts, Refusal};
use crate::assembly::base_move;
use crate::assembly::gates::served;
use crate::assembly::returns::gaps;
use crate::input::{Fault, GapInput, Input, IssueInput, Request, Taker};
use crate::log::{Given, YardLog};
use crate::record::body::{BaseMove, Body, Issue, Question, TakenBy, Task, TaskState, TaskType};
use crate::record::keys::{BlockKey, Handle};
use crate::record::line::GateId;

/// The body `input` writes, completed.
pub(super) fn body(
    log: &YardLog,
    keys: &BTreeMap<Handle, BlockKey>,
    input: &Input,
    body: Body,
    context: &Context,
    facts: &Facts,
) -> Result<Body, Refusal> {
    let before = log.find(&input.id).map(|block| &block.current().body);
    Ok(match (body, &input.request) {
        (Body::Stage(mut stage), _) => {
            if let Some(Body::Stage(held)) = before {
                if stage.station.is_none() {
                    stage.station.clone_from(&held.station);
                }
                // A stage written again with no checks, as to mark it done, keeps those it
                // declared: its runs, QA's proof and the ship request still read them.
                if stage.checks.is_empty() {
                    stage.checks.clone_from(&held.checks);
                }
            }
            Body::Stage(stage)
        }
        // A block written again without its gate still serves it, so that a revision cannot leave
        // the person an approval that passes nothing.
        (Body::Approval(mut approval), Request::Approval(given)) => {
            approval.gate = approval.gate.or_else(|| held_gate(log, input));
            if let Some(Body::Approval(held)) = before {
                approval.intent = given.intent.over(Some(&held.intent));
                approval.answer = given.answer.over(Some(&held.answer));
            }
            Body::Approval(approval)
        }
        (Body::Plan(mut plan), _) => {
            plan.gate = plan.gate.or_else(|| held_gate(log, input));
            Body::Plan(plan)
        }
        (
            Body::Question(question),
            Request::Question {
                issue,
                base_move,
                gap,
                ..
            },
        ) => Body::Question(asked(log, keys, question, (issue, base_move, gap), facts)),
        (
            Body::Task(mut task),
            Request::Task {
                kind,
                closes,
                clears_sub_assembly,
                ..
            },
        ) => {
            task.closes = closes.as_ref().map(|id| keys[id]).or(task.closes);
            let held = match before {
                Some(Body::Task(held)) => Some(held),
                _ => None,
            };
            task.kind = task_type(*kind, held);
            let commit = facts.head.as_ref().filter(|_| log.assembly().is_some());
            complete(&mut task, held, commit);
            // A rule refuses the batch where the sub-assembly the task names has started.
            if *clears_sub_assembly {
                task.sub_assembly = None;
            }
            Body::Task(task)
        }
        (Body::Decision(mut decision), Request::Decision { taken_by, .. }) => {
            if let Some(Body::Decision(held)) = before
                && decision.bears_on.is_empty()
            {
                decision.bears_on.clone_from(&held.bears_on);
            }
            decision.taken_by = taker(log, input, (decision.question, *taken_by), context, facts)?;
            Body::Decision(decision)
        }
        (body, _) => body,
    })
}

/// Who took the decision `input` writes, as the batch says in `taken_by`: the writing agent with
/// its model, or the person who answered the question `question` it settles, else the person behind
/// the writing session; a refusal where it says the person took it and no person is known.
fn taker(
    log: &YardLog,
    input: &Input,
    (question, taken_by): (Option<BlockKey>, Option<Taker>),
    context: &Context,
    facts: &Facts,
) -> Result<Option<TakenBy>, Refusal> {
    Ok(match taken_by {
        None => None,
        Some(Taker::Agent) => Some(TakenBy::Agent {
            agent: context.agent.clone(),
            model: facts.model.clone(),
        }),
        Some(Taker::Person) => Some(person(log, question, facts).ok_or_else(|| {
            Refusal::Faults(vec![Fault::at(
                input,
                "takenBy",
                "says the person took it, and no person is known: neither an answer to its \
                 question nor git's `user.name` and `user.email`",
            )])
        })?),
    })
}

/// Completes `question`, written to `log` with the issue it raises, the commit of the base whose
/// move it asks about or the gap it raises, as the batch names them: an issue's question names its
/// view by key, a base-move question keeps the full id of the commit its name resolved to and what
/// git says of its move, a gap names its sub-assembly and nodes as the main's approved spec diff
/// has them, and each holds the options `loft` gives.
fn asked(
    log: &YardLog,
    keys: &BTreeMap<Handle, BlockKey>,
    mut question: Question,
    (issue, base_move, gap): (&Option<IssueInput>, &Option<String>, &Option<GapInput>),
    facts: &Facts,
) -> Question {
    if let Some(gap) = gap {
        gaps::raise(log, &mut question, gap);
    }
    question.issue = issue.as_ref().map(|issue| match issue {
        IssueInput::Run(run) => Issue::Run(*run),
        IssueInput::Finding { view, rule, node } => Issue::Finding {
            view: keys[view],
            rule: rule.clone(),
            node: *node,
        },
        IssueInput::Review(words) => Issue::Review(words.clone()),
    });
    question.base_move = base_move.as_ref().map(|named| {
        let asked = facts.base.asked.get(named).cloned().unwrap_or_default();
        BaseMove {
            commit: asked.commit.unwrap_or_else(|| named.clone()),
            held: asked.held,
            touched: asked.touched,
        }
    });
    if let Some(assembly) = log.assembly() {
        if question.issue.is_some() {
            question.options = crate::assembly::qa::options(log, &assembly.line);
        } else if let Some(moved) = &question.base_move {
            question.options = base_move::options(log, &assembly.line, moved.held);
        }
    }
    question
}

/// The type of a task the batch gives the type `given`: with none given, the one it has as `held`,
/// the same task as Yard Log holds it, and a new task is regular.
pub(super) fn task_type(given: Option<TaskType>, held: Option<&Task>) -> TaskType {
    given
        .or_else(|| held.map(|held| held.kind))
        .unwrap_or(TaskType::Regular)
}

/// Completes `task` from `held`, the same task as Yard Log holds it: it keeps the issue it closes,
/// the spec nodes it serves, the sub-assembly that works it, with where that runs while it names
/// the same one, and, while it stays dropped, why it was dropped. Made done, it records `commit`,
/// the branch's head where the Yard Log is an Assembly's; done already, the one it has.
fn complete(task: &mut Task, held: Option<&Task>, commit: Option<&String>) {
    if let Some(held) = held {
        task.closes = task.closes.or(held.closes);
        if task.serves.is_empty() {
            task.serves.clone_from(&held.serves);
        }
        if task.sub_assembly.is_none() {
            task.sub_assembly.clone_from(&held.sub_assembly);
        } else if let (Some(given), Some(kept)) = (&mut task.sub_assembly, &held.sub_assembly)
            && given.number == kept.number
        {
            given.started.clone_from(&kept.started);
        }
        if task.state == TaskState::Dropped && task.reason.is_none() {
            task.reason.clone_from(&held.reason);
        }
    }
    task.commit = match (task.state, held) {
        (TaskState::Done, Some(held)) if held.state == TaskState::Done => held.commit.clone(),
        (TaskState::Done, _) => commit.cloned(),
        _ => None,
    };
}

/// The gate the block `input` writes again serves, where Yard Log holds it serving one.
fn held_gate(log: &YardLog, input: &Input) -> Option<GateId> {
    log.find(&input.id).and_then(served).cloned()
}

/// The person who took a decision: whoever answered the question it settles, else the person
/// behind the writing session.
fn person(log: &YardLog, question: Option<BlockKey>, facts: &Facts) -> Option<TakenBy> {
    let answered = question
        .and_then(|key| log.block(key))
        .and_then(|(_, block)| {
            block
                .ordered_responses()
                .into_iter()
                .rev()
                .find(|response| matches!(response.given, Given::Answer { .. }))
        })
        .and_then(|response| match &response.act.actor {
            crate::Actor::Person { name, email } => Some((name.clone(), email.clone())),
            crate::Actor::Agent(_) => None,
        });
    answered
        .or_else(|| facts.person.clone())
        .map(|(name, email)| TakenBy::Person { name, email })
}

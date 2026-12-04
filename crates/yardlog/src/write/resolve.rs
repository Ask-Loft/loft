//! Completing the body of a block of an Assembly from what Yard Log and the caller know: a stage
//! written again keeps its station, and the checks it declared where it names none, an issue and
//! the issue a task closes are named by key, an
//! issue's options are QA and each station before it, a task made done records the branch's
//! head, and a decision records which agent or person took it.

use std::collections::BTreeMap;

use super::{Context, Facts, Refusal};
use crate::input::{Fault, Input, IssueInput, Request, Taker};
use crate::log::{Given, YardLog};
use crate::record::body::{Body, Issue, TakenBy, TaskState};
use crate::record::keys::{BlockKey, Handle};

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
        (Body::Question(mut question), Request::Question { issue, .. }) => {
            question.issue = issue.as_ref().map(|issue| match issue {
                IssueInput::Run(run) => Issue::Run(*run),
                IssueInput::Finding { view, rule, node } => Issue::Finding {
                    view: keys[view],
                    rule: rule.clone(),
                    node: *node,
                },
                IssueInput::Review(words) => Issue::Review(words.clone()),
            });
            if let (Some(_), Some(assembly)) = (&question.issue, log.assembly()) {
                question.options = crate::assembly::qa::options(&assembly.line);
            }
            Body::Question(question)
        }
        (Body::Task(mut task), Request::Task { closes, .. }) => {
            let held = match before {
                Some(Body::Task(held)) => Some(held),
                _ => None,
            };
            task.closes = closes
                .as_ref()
                .map(|id| keys[id])
                .or(task.closes)
                .or_else(|| held.and_then(|held| held.closes));
            if task.serves.is_empty()
                && let Some(held) = held
            {
                task.serves.clone_from(&held.serves);
            }
            let finished = held.is_some_and(|held| held.state == TaskState::Done);
            task.commit = match task.state {
                TaskState::Done if finished => held.and_then(|held| held.commit.clone()),
                TaskState::Done if log.assembly().is_some() => facts.head.clone(),
                _ => None,
            };
            Body::Task(task)
        }
        (Body::Decision(mut decision), Request::Decision { taken_by, .. }) => {
            decision.taken_by = match taken_by {
                None => None,
                Some(Taker::Agent) => Some(TakenBy::Agent {
                    agent: context.agent.clone(),
                    model: facts.model.clone(),
                }),
                Some(Taker::Person) => {
                    Some(person(log, decision.question, facts).ok_or_else(|| {
                        Refusal::Faults(vec![Fault::at(
                            input,
                            "takenBy",
                            "says the person took it, and no person is known: neither an \
                             answer to its question nor git's `user.name` and `user.email`",
                        )])
                    })?)
                }
            };
            Body::Decision(decision)
        }
        (body, _) => body,
    })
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

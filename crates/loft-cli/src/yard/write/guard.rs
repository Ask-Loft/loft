//! The guards of `loft yard write` (the Feature "Guard each mode"): a batch that makes a stage
//! `active` or sends a plan while its writer is in `spec`, or sends an approval in `spec` with no
//! `spec-change` view at the tree's state root, in Yard Log or in the batch itself, is refused at
//! `enforce` and written with a warning at `warn`. Each breach is posted as a `guard` event.

use std::path::Path;

use yardlog::guards::{Action, Response};
use yardlog::input::{Input, Request};
use yardlog::{Agent, Time, YardLog};
use yardlog_store::home::Home;

use super::{Branch, Failure, Held, activates, failure, log_of, revision_of};
use crate::yard::guard::{self, Judged};

/// The breaches of the batch `inputs`, sent or not, that `agent` writes in the tree whose top is
/// `root` and whose Yard Log `log` is open, each posted as a `guard` event.
fn judge(
    agent: &Agent,
    (log, root): (&YardLog, &Path),
    (inputs, send): (&[Input], bool),
    activates: bool,
    at: Time,
) -> Vec<Judged> {
    let sends =
        |kind: fn(&Request) -> bool| send && inputs.iter().any(|input| kind(&input.request));
    let actions = [
        (activates, Action::StageActive),
        (
            sends(|request| matches!(request, Request::Plan(_))),
            Action::PlanSent,
        ),
        (
            sends(|request| matches!(request, Request::Approval(_))),
            Action::ApprovalSent,
        ),
    ];
    // A `spec-change` view the batch records is computed over the tree as it now stands.
    let viewed = inputs.iter().any(|input| {
        matches!(&input.request, Request::Loft(request) if request.view == yardlog::body::View::SpecChange)
    });
    let home = Home::from_env();
    let judged: Vec<Judged> = actions
        .into_iter()
        .filter(|(taken, _)| *taken)
        .filter_map(|(_, action)| {
            guard::judge_with(home.as_ref(), agent, (log, root), &action, |facts| {
                facts.gate.view_at_root |= viewed;
            })
        })
        .collect();
    let events: Vec<serde_json::Value> = judged
        .iter()
        .map(|judged| judged.event(agent, root, at))
        .collect();
    if !events.is_empty() {
        crate::yard::post::to_running(&serde_json::Value::Array(events));
    }
    judged
}

/// The breaches of the batch `inputs` that `agent` writes on `branch`, whose Yard Log is `held`:
/// a refusal where the level refuses one, with nothing written; else the breaches, whose
/// warnings the written result gives.
pub fn screen(
    branch: &Branch,
    held: &Held,
    agent: &Agent,
    batch: (&[Input], bool),
    at: Time,
) -> Result<Vec<Judged>, Failure> {
    let judged = match log_of(held) {
        Some(log) if log.root.closed.is_none() => judge(
            agent,
            (log, &branch.place().tree),
            batch,
            activates(Some(log), batch.0),
            at,
        ),
        _ => Vec::new(),
    };
    let refusals = refusals(&judged);
    if refusals.is_empty() {
        return Ok(judged);
    }
    let errors = refusals
        .iter()
        .map(|message| failure::error("guard", message))
        .collect();
    Err(Failure::Refused {
        fields: branch.fields(revision_of(held)),
        errors,
    })
}

/// The refusals among `judged`, each a breach's words.
fn refusals(judged: &[Judged]) -> Vec<String> {
    words(judged, Response::Refuse)
}

/// The warnings among `judged`, each a breach's words.
pub fn warnings(judged: &[Judged]) -> Vec<String> {
    words(judged, Response::Tell)
}

fn words(judged: &[Judged], response: Response) -> Vec<String> {
    judged
        .iter()
        .filter(|judged| judged.response == response)
        .map(|judged| judged.breach.message())
        .collect()
}

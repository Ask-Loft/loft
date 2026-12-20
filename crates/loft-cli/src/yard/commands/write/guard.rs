//! The guards of `loft yard write` (the Feature "Guard each mode"): a batch that makes a stage
//! `active` or sends a plan while its writer is in `spec`, or sends an approval in `spec` with no
//! `spec-change` view at the tree's state root, in Yard Log or in the batch itself, is refused at
//! `enforce` and written with a warning at `warn`. Each breach is posted as a `guard` event: a
//! refusal at once, any other once the batch is written.

use std::path::Path;

use yardlog::guards::{Action, Response};
use yardlog::input::{Input, Request};
use yardlog::{Agent, Time, YardLog};

use super::{Branch, Failure, Held, activates, failure, log_of, revision_of};
use crate::yard::session::guard::{self, Judged, Pending, Subject};

/// The breaches of the batch `inputs`, sent or not, that `subject` writes in the tree whose top is
/// `root` and whose Yard Log `log` is open.
fn judge(
    subject: Subject,
    (log, root): (&YardLog, &Path),
    (inputs, send): (&[Input], bool),
) -> Vec<Judged> {
    let sends =
        |kind: fn(&Request) -> bool| send && inputs.iter().any(|input| kind(&input.request));
    let actions: Vec<Action> = [
        (activates(Some(log), inputs), Action::StageActive),
        (
            sends(|request| matches!(request, Request::Plan(_))),
            Action::PlanSent,
        ),
        (
            sends(|request| matches!(request, Request::Approval(_))),
            Action::ApprovalSent,
        ),
    ]
    .into_iter()
    .filter_map(|(taken, action)| taken.then_some(action))
    .collect();
    // A `spec-change` view the batch records is computed over the tree as it now stands, and
    // records its state root only where the tree has one.
    let viewed = inputs.iter().any(|input| {
        matches!(&input.request, Request::Loft(request) if request.view == yardlog::record::body::View::SpecChange)
    }) && guard::has_state_root(root);
    guard::judge(subject, (log, root), &actions, viewed)
}

/// Posts each of `judged`, breaches of `agent`'s write in the tree whose top is `root`, as a
/// `guard` event.
pub fn post(judged: &[Judged], agent: &Agent, root: &Path, at: Time) {
    let events: Vec<serde_json::Value> = judged
        .iter()
        .map(|judged| judged.event(agent, root, at))
        .collect();
    if !events.is_empty() {
        crate::yard::page::post::to_running(&serde_json::Value::Array(events));
    }
}

/// The breaches of the batch `inputs` that `agent` writes on `branch`, whose Yard Log is `held`,
/// heard with the events `pending` gives of those the agent's adapter has yet to post:
/// a refusal where the level refuses one, with nothing written and its breaches posted; else the
/// breaches, which [`post`] posts once the batch is written and whose warnings the written
/// result gives.
pub fn screen(
    branch: &Branch,
    held: &Held,
    (agent, pending): (&Agent, Pending),
    batch: (&[Input], bool),
    at: Time,
) -> Result<Vec<Judged>, Failure> {
    let pending = || pending(agent);
    let subject = Subject::holding(agent, &pending);
    let judged = match log_of(held) {
        Some(log) if log.root.closed.is_none() => judge(subject, (log, branch.tree()), batch),
        _ => Vec::new(),
    };
    let refusals = words(&judged, Response::Refuse);
    if refusals.is_empty() {
        return Ok(judged);
    }
    let refused: Vec<Judged> = judged
        .into_iter()
        .filter(|judged| judged.response() == Response::Refuse)
        .collect();
    post(&refused, agent, branch.tree(), at);
    let errors = refusals
        .iter()
        .map(|message| failure::error("guard", message))
        .collect();
    Err(Failure::Refused {
        fields: branch.fields(revision_of(held)),
        errors,
    })
}

/// The warnings among `judged`, each a breach's words.
pub fn warnings(judged: &[Judged]) -> Vec<String> {
    words(judged, Response::Tell)
}

fn words(judged: &[Judged], response: Response) -> Vec<String> {
    judged
        .iter()
        .filter(|judged| judged.response() == response)
        .map(|judged| judged.breach.message())
        .collect()
}

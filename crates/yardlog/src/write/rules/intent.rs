//! The rules an Assembly's intent is held to: only the block that serves intent agreed holds its
//! aims, what it keeps and what it leaves out; sent, it holds an aim, and a reason for each aim
//! and each thing left out; and agreed, it changes only once the Assembly is sent back to Intent.

use crate::assembly::gates::served;
use crate::input::{ApprovalInput, Fault, Input};
use crate::log::YardLog;
use crate::record::body::{Approval, Body};
use crate::record::intent::Reasoned;
use crate::record::line::{GateId, INTENT_AGREED};

/// The faults of the approval `input` writes, before the batch is applied.
pub(super) fn faults(log: &YardLog, input: &Input, approval: &ApprovalInput) -> Vec<Fault> {
    let held = log.find(&input.id);
    let gate = (approval.gate.as_ref()).or_else(|| held.and_then(served));
    if !gate.is_some_and(is_intent) {
        return misplaced(input, approval);
    }
    match held.map(|block| &block.current().body) {
        Some(Body::Approval(held)) if is_past_order(log) => rewritten(input, held, approval),
        _ => Vec::new(),
    }
}

fn is_intent(gate: &GateId) -> bool {
    gate.as_str() == INTENT_AGREED
}

/// Whether the Assembly stands past the first station of its line.
fn is_past_order(log: &YardLog) -> bool {
    log.assembly().is_some_and(|assembly| {
        (assembly.current())
            .and_then(|cycle| assembly.line.station(&cycle.station))
            .is_some_and(|(at, _)| at > 0)
    })
}

/// Each field of an intent given to another approval.
fn misplaced(input: &Input, approval: &ApprovalInput) -> Vec<Fault> {
    let refuse = |field| {
        Fault::at(
            input,
            field,
            format!("is held by only the intent, the `approval` that serves `{INTENT_AGREED}`"),
        )
    };
    approval.intent.given().into_iter().map(refuse).collect()
}

/// Each part of the agreed intent `held` that `approval` changes.
fn rewritten(input: &Input, held: &Approval, approval: &ApprovalInput) -> Vec<Fault> {
    let intent = approval.intent.over(Some(&held.intent));
    [
        ("markdown", held.markdown != approval.markdown),
        ("aims", held.intent.aims != intent.aims),
        ("keeps", held.intent.keeps != intent.keeps),
        ("leavesOut", held.intent.leaves_out != intent.leaves_out),
    ]
    .into_iter()
    .filter(|(_, changes)| *changes)
    .map(|(field, _)| {
        Fault::at(
            input,
            field,
            "an agreed intent changes only once the Assembly is sent back to Intent",
        )
    })
    .collect()
}

/// What an intent sent to the person lacks, as the batch leaves it in `next`.
pub(super) fn lacking(next: &YardLog, input: &Input) -> Vec<Fault> {
    let Some(Body::Approval(approval)) = next.find(&input.id).map(|block| &block.current().body)
    else {
        return Vec::new();
    };
    let intent = &approval.intent;
    let mut faults = Vec::new();
    if intent.aims.is_empty() {
        faults.push(Fault::at(
            input,
            "aims",
            "holds no aim: list what the work achieves, each aim with why the problem is not \
             solved without it in its `because`",
        ));
    }
    faults.extend(unreasoned(input, "aims", &intent.aims));
    faults.extend(unreasoned(input, "leavesOut", &intent.leaves_out));
    faults
}

/// A fault for each thing of the list `field` that gives no reason.
pub(super) fn unreasoned(input: &Input, field: &str, list: &[Reasoned]) -> Vec<Fault> {
    (list.iter())
        .filter(|item| item.because.is_none())
        .map(|item| {
            let message = format!(
                "gives no reason for \"{}\": say why in its `because`",
                item.what
            );
            Fault::at(input, field, message)
        })
        .collect()
}

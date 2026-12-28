//! The rules an Assembly's intent is held to: only the block that serves intent agreed holds its
//! aims, what it keeps, what it leaves out, its size and its split; sent, it holds an aim, a
//! reason for each aim and each thing left out, and a size, and each sub-assembly of its split is
//! whole and meets aims of its own that the intent holds; and agreed, it changes only once the
//! Assembly is sent back to Intent. A sub-assembly writes no intent: its main's is its own.

use crate::assembly::gates::served;
use crate::input::{ApprovalInput, Fault, Input};
use crate::log::YardLog;
use crate::record::body::{Approval, Body};
use crate::record::intent::{Intent, Reasoned, SubPlan};
use crate::record::line::{GateId, INTENT_AGREED};

/// The faults of the approval `input` writes, before the batch is applied.
pub(super) fn faults(log: &YardLog, input: &Input, approval: &ApprovalInput) -> Vec<Fault> {
    let held = log.find(&input.id);
    let gate = (approval.gate.as_ref()).or_else(|| held.and_then(served));
    if !gate.is_some_and(is_intent) {
        return misplaced(input, approval);
    }
    if log.is_sub_assembly() {
        return vec![Fault::at(input, "gate", SUB_ASSEMBLY_INTENT)];
    }
    match held.map(|block| &block.current().body) {
        Some(Body::Approval(held)) if is_past_order(log) => rewritten(input, held, approval),
        _ => Vec::new(),
    }
}

/// Why a sub-assembly's approval serving intent agreed is refused.
const SUB_ASSEMBLY_INTENT: &str = "the main Assembly's intent is the sub-assembly's: the person \
     agreed it when they agreed the main's, so a sub-assembly sends no intent of its own; an \
     intent changes in the main";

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
        ("size", held.intent.size != intent.size),
        ("split", held.intent.split != intent.split),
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
    if intent.size.is_none() {
        faults.push(Fault::at(
            input,
            "size",
            "holds no size: size the work with `loft yard assembly size`, and give in `size` the \
             size it gives, where it came from and the reach it was sized by",
        ));
    }
    let split = unsplit(intent).into_iter();
    faults.extend(split.map(|message| Fault::at(input, "split", message)));
    faults
}

/// What is wrong with the split of `intent`: each sub-assembly that lacks a part, each aim a
/// sub-assembly names that the intent does not hold, and each aim given to more than one.
fn unsplit(intent: &Intent) -> Vec<String> {
    let numbered: Vec<(u32, &SubPlan)> = (1..).zip(&intent.split).collect();
    let mut messages = Vec::new();
    for (number, planned) in &numbered {
        let lacking = planned.lacking();
        if !lacking.is_empty() {
            let fields: Vec<String> = lacking.iter().map(|field| format!("`{field}`")).collect();
            messages.push(format!(
                "{} lacks {}: each sub-assembly gives its `name`, the `aims` it meets, its `size` \
                 and, in `hiddenBy`, how its part is kept from the system's users until the main \
                 Assembly ships",
                named(*number, planned),
                fields.join(", "),
            ));
        }
    }
    let aims = u32::try_from(intent.aims.len()).unwrap_or(u32::MAX);
    let held = match aims {
        0 => "the intent holds no aim".to_owned(),
        1 => "the intent holds the aim 1 alone".to_owned(),
        _ => format!("the intent's aims are 1 to {aims}"),
    };
    for (number, planned) in &numbered {
        for aim in planned.aims.iter().filter(|aim| **aim > aims) {
            messages.push(format!(
                "{} names the aim {aim}, which the intent does not hold: {held}",
                named(*number, planned)
            ));
        }
    }
    for aim in 1..=aims {
        let given: Vec<String> = (numbered.iter())
            .filter(|(_, planned)| planned.aims.contains(&aim))
            .map(|(number, planned)| named(*number, planned))
            .collect();
        if given.len() > 1 {
            messages.push(format!(
                "the aim {aim} is given to {}: give each aim to one sub-assembly",
                given.join(" and ")
            ));
        }
    }
    messages.extend(unordered(&numbered));
    messages
}

/// Each number a sub-assembly of the split `numbered` names in `waitsOn` that is not the number
/// of a sub-assembly before it, so that no sub-assembly waits on another in a circle.
fn unordered(numbered: &[(u32, &SubPlan)]) -> Vec<String> {
    let held = u32::try_from(numbered.len()).unwrap_or(u32::MAX);
    let mut messages = Vec::new();
    for (number, planned) in numbered {
        for waited in planned.waits_on.iter().filter(|waited| **waited >= *number) {
            let why = if *waited > held {
                "which the split does not hold"
            } else {
                "which is not before it in the split"
            };
            messages.push(format!(
                "{} waits on {waited}, {why}: a sub-assembly waits only on those before it, so \
                 that none waits on another in a circle",
                named(*number, planned)
            ));
        }
    }
    messages
}

/// The sub-assembly `planned` of a split, by its number and its name where it has one.
pub(super) fn named(number: u32, planned: &SubPlan) -> String {
    match &planned.name {
        Some(name) => format!("the sub-assembly {number} (\"{name}\")"),
        None => format!("the sub-assembly {number}"),
    }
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

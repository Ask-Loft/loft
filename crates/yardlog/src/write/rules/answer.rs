//! The rules a spec diff's answer is held to: only the `approval` that serves spec approved holds
//! one, in place of Markdown, where the agreed intent holds aims; and sent, it answers each point
//! of that intent exactly once, and leaves no node of the change without a point it meets or a
//! decision behind it. A sub-assembly sends no spec diff: its main accepts its part.

use crate::assembly::answered::{self, Touched};
use crate::assembly::gates::served;
use crate::input::{ApprovalInput, Fault, Input};
use crate::log::YardLog;
use crate::query::spec_view;
use crate::record::answer::{Answer, Met};
use crate::record::body::Body;
use crate::record::intent::Intent;
use crate::record::line::SPEC_APPROVED;

/// Whether the approval `input` writes serves spec approved, by the gate it names or held.
fn is_spec_diff(log: &YardLog, input: &Input, approval: &ApprovalInput) -> bool {
    (approval.gate.as_ref())
        .or_else(|| log.find(&input.id).and_then(served))
        .is_some_and(|gate| gate.as_str() == SPEC_APPROVED)
}

/// The faults of the approval `input` writes, before the batch is applied.
pub(super) fn faults(log: &YardLog, input: &Input, approval: &ApprovalInput) -> Vec<Fault> {
    let refuse = |message: &str| {
        (approval.answer.given().into_iter())
            .map(|field| Fault::at(input, field, message))
            .collect()
    };
    if !is_spec_diff(log, input, approval) {
        return refuse(&format!(
            "is held by only the `approval` that serves `{SPEC_APPROVED}`"
        ));
    }
    if log.is_sub_assembly() {
        return vec![Fault::at(input, "gate", SUB_ASSEMBLY_SPEC)];
    }
    if crate::assembly::gates::intent(log).is_none() {
        return Vec::new();
    }
    if answered::asked(log).is_none() {
        return refuse(
            "the agreed intent holds no aims to answer: say in `markdown` what the person approves",
        );
    }
    if approval.markdown.trim().is_empty() {
        return Vec::new();
    }
    vec![Fault::at(
        input,
        "markdown",
        "the answer to the intent takes its place: name in `answers` the nodes that meet each \
         point of the intent, and write no prose",
    )]
}

/// Why a sub-assembly's approval serving spec approved is refused.
const SUB_ASSEMBLY_SPEC: &str = "the main accepts the sub-assembly's part: the person approved \
     it when they approved the main Assembly's spec diff, so a sub-assembly sends no spec diff of \
     its own. Record a `spec-change` view that holds the part and nothing else, and the gate \
     passes by that approval; a change of the part goes through the main's Specify";

/// Whether the approval `input` writes needs no words: it serves spec approved, and the agreed
/// intent holds aims to answer, or none is agreed yet and it holds an answer.
pub(super) fn stands_for_words(log: &YardLog, input: &Input, approval: &ApprovalInput) -> bool {
    let holds_answer = || {
        let held = match log.find(&input.id).map(|block| &block.current().body) {
            Some(Body::Approval(held)) => Some(&held.answer),
            _ => None,
        };
        approval.answer.over(held) != Answer::default()
    };
    is_spec_diff(log, input, approval)
        && (answered::asked(log).is_some()
            || (crate::assembly::gates::intent(log).is_none() && holds_answer()))
}

/// What a spec diff sent to the person lacks, as the batch leaves it in `next`.
pub(super) fn lacking(next: &YardLog, input: &Input) -> Vec<Fault> {
    let Some(block) = next.find(&input.id) else {
        return Vec::new();
    };
    let (Some(intent), Body::Approval(approval)) = (answered::asked(next), &block.current().body)
    else {
        return Vec::new();
    };
    let mut faults = unanswered(input, intent, &approval.answer);
    faults.extend(super::intent::unreasoned(
        input,
        "open",
        &approval.answer.open,
    ));
    let viewed = spec_view(next, block.key).and_then(|(view, _)| match &view.current().body {
        Body::Loft(loft) => Some(&loft.report),
        _ => None,
    });
    let unexplained = viewed.map_or_else(Vec::new, |report| {
        answered::unexplained(next, &approval.answer, report)
    });
    if !unexplained.is_empty() {
        faults.push(Fault::at(
            input,
            "answers",
            unexplained_message(&unexplained),
        ));
    }
    faults
}

/// The faults of `answer` against the points of `intent`: each point it leaves out or answers
/// twice, each number that is no point, and each entry that neither names a node nor says why.
fn unanswered(input: &Input, intent: &Intent, answer: &Answer) -> Vec<Fault> {
    let mut messages: Vec<String> = (answered::points(intent))
        .filter_map(|point| {
            let times = (answer.answers.iter())
                .filter(|met| met.to == point.number)
                .count();
            let fault = match times {
                1 => return None,
                0 => "leaves out",
                _ => "answers more than once",
            };
            Some(format!(
                "{fault} the point {} of the intent, \"{}\": answer each point in one entry",
                point.number, point.words
            ))
        })
        .collect();
    let points = answered::points(intent).count();
    let is_point = |met: &Met| answered::points(intent).any(|point| point.number == met.to);
    for met in &answer.answers {
        if !is_point(met) {
            messages.push(format!(
                "answers the point {}, and the points of the intent are 1 to {points}",
                met.to
            ));
        } else if met.met_by.is_empty() && met.because.is_none() {
            messages.push(format!(
                "names no node that meets the point {}: name each in `metBy`, or say in \
                 `because` why none does",
                met.to
            ));
        }
    }
    (messages.into_iter())
        .map(|message| Fault::at(input, "answers", message))
        .collect()
}

fn unexplained_message(nodes: &[Touched<'_>]) -> String {
    let named: Vec<String> = (nodes.iter())
        .map(|node| format!("{} `{}` \"{}\"", node.kind, node.key, node.name))
        .collect();
    format!(
        "the change touches nodes that meet no point of the intent and that no decision bears on: \
         {}. Name each in the `metBy` of the point it meets, or record the decision behind it, \
         with the node in its `bearsOn`",
        named.join("; ")
    )
}

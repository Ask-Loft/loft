//! The gaps a main Assembly's sub-assemblies raise in its Yard Log (the Feature "Raise a spec gap
//! in the main"): a question whose `gap` names the sub-assembly whose Build found what its part does
//! not say, and the nodes of that part it stands on. `loft` completes the gap with the
//! sub-assembly's name and branch and each node's kind and name, and gives it two options: to send
//! the main back to Specify, which makes the gap, the sub-assembly and its nodes the return's
//! reason, and to set it aside. A gap reads as open until the person answers it, and then as
//! closed by the return it started or as set aside, as an answer in their own words alone sets it.

use std::collections::BTreeSet;

use crate::assembly::{answered, parts};
use crate::input::GapInput;
use crate::log::{Block, Given, Response, YardLog};
use crate::query::{self, task_for};
use crate::record::assembly::Return;
use crate::record::body::{Body, Choice, Gap, GapSub, Question, TouchedNode};
use crate::record::keys::Key;
use crate::record::line::{Line, SPECIFY, StationId};

/// The option that sends the main back to Specify.
const SEND_BACK: &str = "Send back to Specify";

/// The option that sets the gap aside.
const SET_ASIDE: &str = "Set aside";

/// Completes `question`, which raises the gap `raised` in the main whose Yard Log is `main`: its
/// gap names the sub-assembly with the name its split gives it and the branch it started on, and
/// each node with its kind and name in the sub-assembly's part; and it holds the two options
/// `loft` gives a gap.
pub(crate) fn raise(main: &YardLog, question: &mut Question, raised: &GapInput) {
    question.gap = Some(completed(main, raised));
    question.options = options();
}

/// Where the person's answer to the gap `gap` of `question`, the first of the labels `chosen`,
/// sends the main on `line`: back to Specify, with the gap's prompt, the sub-assembly that raised
/// it and each node it stands on as the return's reason; none where the answer sets it aside.
#[must_use]
pub(crate) fn sent_back<'a>(
    line: &'a Line,
    (question, gap): (&Question, &Gap),
    chosen: &[String],
) -> Option<(&'a StationId, String)> {
    chosen.first().filter(|label| *label == SEND_BACK)?;
    let specify = line.stations.iter().find(|at| at.id.as_str() == SPECIFY)?;
    Some((&specify.id, reason(question, gap)))
}

/// The nodes `raised` names that the part of its sub-assembly, as the main whose Yard Log is
/// `main` approved it, does not hold.
#[must_use]
pub(crate) fn outside(main: &YardLog, raised: &GapInput) -> Vec<Key> {
    let part = part_of(main, raised.number);
    (raised.nodes.iter())
        .filter(|key| !part.iter().any(|node| node.key == **key))
        .copied()
        .collect()
}

/// What closed a gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closure<'a> {
    /// The return the person's answer started, which names it.
    Returned(&'a Return),
    /// The person's answer that set it aside.
    SetAside(&'a Response),
}

/// What closed the gap the question `block` raises, where something did: the return that names
/// it, or the person's answer that set it aside, by its option or in their own words alone.
#[must_use]
pub fn closure<'a>(log: &'a YardLog, block: &'a Block) -> Option<Closure<'a>> {
    of(block)?;
    let returns = log.assembly().map_or(&[][..], |assembly| &assembly.returns);
    if let Some(back) = returns.iter().find(|back| back.gaps.contains(&block.key)) {
        return Some(Closure::Returned(back));
    }
    let response = query::counted(log, block)?;
    match &response.given {
        Given::Answer { chosen, .. } if chosen.first().is_none_or(|c| c == SET_ASIDE) => {
            Some(Closure::SetAside(response))
        }
        _ => None,
    }
}

/// The questions of `log` that raise a gap still open, in the order of their stages: each block
/// with its question and the gap it raises.
#[must_use]
pub fn open(log: &YardLog) -> Vec<(&Block, &Question, &Gap)> {
    (log.blocks())
        .filter(|block| closure(log, block).is_none())
        .filter_map(|block| of(block).map(|(question, gap)| (block, question, gap)))
        .collect()
}

/// The gap the question `block` raises, where it raises one.
fn of(block: &Block) -> Option<(&Question, &Gap)> {
    match &block.current().body {
        Body::Question(question) => question.gap.as_ref().map(|gap| (question, gap)),
        _ => None,
    }
}

/// The options of a gap, which `loft` gives it.
fn options() -> Vec<Choice> {
    let choice = |label: &str, detail: &str| Choice {
        label: label.to_owned(),
        detail: Some(detail.to_owned()),
        recommended: false,
    };
    vec![
        choice(
            SEND_BACK,
            "Send the main Assembly back to Specify, with the gap as the return's reason; its \
             sub-assemblies at work pause until its spec diff is approved again.",
        ),
        choice(
            SET_ASIDE,
            "Keep the main Assembly at its station and the part as approved; the gap closes.",
        ),
    ]
}

/// The nodes of the part of the sub-assembly `number` of the main whose Yard Log is `main`, as its
/// approved spec diff gives them: each by its key, its kind and its name; none where no spec diff
/// was approved or the split holds no such sub-assembly.
fn part_of(main: &YardLog, number: u32) -> Vec<TouchedNode> {
    let parts = parts::approved(main, &BTreeSet::new());
    let part = parts.and_then(|parts| parts.subs.into_iter().find(|p| p.number == number));
    (part.into_iter().flat_map(|part| part.nodes))
        .map(|node| TouchedNode {
            key: node.key,
            kind: node.kind.to_owned(),
            name: node.name.to_owned(),
        })
        .collect()
}

/// The gap `raised` names in the main whose Yard Log is `main`, completed: the sub-assembly with
/// the name its split gives it and the branch it started on, and each node with its kind and name
/// in the sub-assembly's part.
fn completed(main: &YardLog, raised: &GapInput) -> Gap {
    let part = part_of(main, raised.number);
    let named = |key: &Key| {
        (part.iter().find(|node| node.key == *key).cloned()).unwrap_or_else(|| TouchedNode {
            key: *key,
            kind: String::new(),
            name: String::new(),
        })
    };
    Gap {
        sub: sub_of(main, raised.number),
        nodes: raised.nodes.iter().map(named).collect(),
    }
}

/// The sub-assembly `number` of the main whose Yard Log is `main`: the name its split gives it, or
/// its branch where the split names none, and the branch it started on.
fn sub_of(main: &YardLog, number: u32) -> GapSub {
    let branch = (task_for(main, number))
        .and_then(|task| task.sub_assembly.as_ref())
        .and_then(|sub| sub.started.as_ref())
        .map(|started| started.branch.clone())
        .unwrap_or_default();
    let name = answered::asked(main)
        .and_then(|intent| answered::sub(intent, number))
        .and_then(|planned| planned.name.clone())
        .unwrap_or_else(|| branch.clone());
    GapSub {
        number,
        name,
        branch,
    }
}

/// The reason a return the person's answer to the gap `question` raises starts with: its prompt,
/// the sub-assembly that raised it and each node it stands on.
fn reason(question: &Question, gap: &Gap) -> String {
    format!(
        "{}\n\nA gap that sub-assembly {} (\"{}\") raised in its part, on `{}`, {}.",
        question.prompt,
        gap.sub.number,
        gap.sub.name,
        gap.sub.branch,
        stands_on(&gap.nodes)
    )
}

/// The nodes a gap stands on, in words: each by its kind, its key and its name.
fn stands_on(nodes: &[TouchedNode]) -> String {
    if nodes.is_empty() {
        return "on no node of its part".to_owned();
    }
    let named: Vec<String> = (nodes.iter())
        .map(|node| format!("the {} `{}` (\"{}\")", node.kind, node.key, node.name))
        .collect();
    format!("on {}", named.join(", "))
}

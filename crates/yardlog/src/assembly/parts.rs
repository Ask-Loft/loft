//! The parts of a main Assembly's spec diff (the Feature "Split the work into sub-assemblies"):
//! what each sub-assembly of its split carries into the base, and what stays with the main. A
//! sub-assembly's part holds each node of the spec diff that the answer to the intent names under
//! an aim the sub-assembly meets, and each beneath such a node; then, until no more come, each
//! node the spec diff adds that a node of the part references or holds beneath it. A node named
//! under the aims of two sub-assemblies is in the part of each. The main's own part holds each
//! node of the spec diff in no sub-assembly's part, and the part of each sub-assembly whose task
//! the main dropped, but for the nodes the base already holds. A sub-assembly takes its part,
//! with the commit its main pinned and the person's approval, from its main (`taken`).

use std::collections::BTreeSet;

use super::answered::{Change, Touch, Touched};
use super::gates;
use crate::log::{Block, Version, YardLog, order};
use crate::query::spec_view;
use crate::record::answer::Answer;
use crate::record::assembly::Accepted;
use crate::record::body::{Body, TaskState};
use crate::record::datum::Datum;
use crate::record::intent::SubPlan;
use crate::record::keys::{BlockKey, Key};
use crate::record::line::{GateId, SPEC_APPROVED};

/// One sub-assembly's part of a main Assembly's spec diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part<'a> {
    /// The sub-assembly's number in the split, from 1.
    pub number: u32,
    pub name: Option<&'a str>,
    /// Whether the main dropped the task that names the sub-assembly, which gives its part to
    /// the main.
    pub dropped: bool,
    /// Its nodes, each as the spec diff touches it, in the order the spec diff's report lists
    /// them.
    pub nodes: Vec<Touched<'a>>,
}

impl Part<'_> {
    /// Whether it holds a criterion that the spec diff adds or changes, which the sub-assembly's
    /// own tests can measure.
    #[must_use]
    pub fn is_measured(&self) -> bool {
        (self.nodes.iter()).any(|node| node.kind == "criterion" && node.touch != Touch::Removed)
    }
}

/// The parts of a main Assembly's spec diff: each sub-assembly's, in the order of the split, and
/// the main's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts<'a> {
    pub subs: Vec<Part<'a>>,
    pub main: Vec<Touched<'a>>,
}

/// The parts of the spec diff whose view recorded `report`, as `answer` names the nodes that meet
/// each aim of the intent whose split is `split`. Each sub-assembly whose number `dropped` holds
/// gives its part to the main, but for the nodes `settled` holds: those the base already holds as
/// the spec diff has them.
#[must_use]
pub fn of<'a>(
    report: &'a Datum,
    answer: &Answer,
    split: &'a [SubPlan],
    dropped: &BTreeSet<u32>,
    settled: &BTreeSet<Key>,
) -> Parts<'a> {
    let change = Change::of(report);
    let subs: Vec<Part<'a>> = (1..)
        .zip(split)
        .map(|(number, planned): (u32, &SubPlan)| {
            let named = (answer.answers.iter())
                .filter(|met| planned.aims.contains(&met.to))
                .flat_map(|met| met.met_by.iter().copied())
                .collect();
            Part {
                number,
                name: planned.name.as_deref(),
                dropped: dropped.contains(&number),
                nodes: change.part(&named),
            }
        })
        .collect();
    let keys = |part: &Part<'a>| part.nodes.iter().map(|node| node.key).collect::<Vec<_>>();
    let given_back: BTreeSet<Key> = (subs.iter().filter(|part| part.dropped))
        .flat_map(keys)
        .filter(|key| !settled.contains(key))
        .collect();
    let parted: BTreeSet<Key> = (subs.iter().flat_map(keys))
        .filter(|key| !given_back.contains(key))
        .collect();
    let main = change.but(&parted);
    Parts { subs, main }
}

/// The numbers of the sub-assemblies whose task the main Assembly whose Yard Log is `log` dropped.
#[must_use]
pub(crate) fn dropped(log: &YardLog) -> BTreeSet<u32> {
    (log.blocks())
        .filter_map(|block| match &block.current().body {
            Body::Task(task) if task.state == TaskState::Dropped => task.sub_assembly.as_ref(),
            _ => None,
        })
        .map(|sub| sub.number)
        .collect()
}

/// The report the `spec-change` view `block` recorded, where it is one.
#[must_use]
pub(crate) fn report(block: &Block) -> Option<&Datum> {
    match &block.current().body {
        Body::Loft(loft) => Some(&loft.report),
        _ => None,
    }
}

/// What the parts of a main Assembly's approved spec diff are taken from: the report of the view
/// the gate spec approved last pinned, the answer the person approved with it, and the split of
/// the intent that answer answers, which holds a sub-assembly.
struct Approved<'a> {
    report: &'a Datum,
    answer: &'a Answer,
    split: &'a [SubPlan],
}

impl<'a> Approved<'a> {
    fn of(log: &'a YardLog) -> Option<Self> {
        let pin = (log.assembly()?.pins.iter()).max_by_key(|pin| (pin.act.at, pin.act.revision))?;
        let (_, view) = log.block(pin.view)?;
        let version = approval(log, pin.view)?;
        let (Body::Approval(approval), Some((_, intent))) =
            (&version.body, gates::intent_at(log, version))
        else {
            return None;
        };
        let Body::Approval(agreed) = &intent.body else {
            return None;
        };
        let split = &agreed.intent.split[..];
        (!split.is_empty()).then_some(Self {
            report: report(view)?,
            answer: &approval.answer,
            split,
        })
    }
}

/// The version of the approval serving spec approved that follows the view `view` in its stage,
/// as the person approved it last.
fn approval(log: &YardLog, view: BlockKey) -> Option<&Version> {
    let serves = |block: &&Block| {
        gates::served(block).is_some_and(|gate| gate.as_str() == SPEC_APPROVED)
            && spec_view(log, block.key).is_some_and(|(found, _)| found.key == view)
    };
    (log.blocks().filter(serves))
        .filter_map(gates::last_approval)
        .max_by_key(|(response, _)| order(&response.act, response.key.key()))
        .map(|(_, version)| version)
}

/// The parts of the main Assembly whose Yard Log is `log`, by the spec diff the gate spec approved
/// last approved; none where the intent that spec diff answers holds no split, or no spec diff is
/// approved. Each sub-assembly whose task the main dropped gives its part to the main, but for
/// the nodes `settled` holds: those the base already holds as the spec diff has them.
#[must_use]
pub fn approved<'a>(log: &'a YardLog, settled: &BTreeSet<Key>) -> Option<Parts<'a>> {
    let approved = Approved::of(log)?;
    let dropped = dropped(log);
    Some(of(
        approved.report,
        approved.answer,
        approved.split,
        &dropped,
        settled,
    ))
}

/// The criteria the approved spec diff of the main Assembly whose Yard Log is `log` adds or
/// changes, its sub-assemblies' parts included, which QA's proof of the main covers as its own
/// whether the base now holds them or a dropped sub-assembly left them to the main (the Feature
/// "Ship a split feature"); none where it is no main, or no spec diff is approved.
#[must_use]
pub fn criteria(log: &YardLog) -> BTreeSet<Key> {
    let Some(approved) = Approved::of(log) else {
        return BTreeSet::new();
    };
    (super::answered::touched(approved.report).into_iter())
        .filter(|node| node.kind == "criterion" && node.touch != Touch::Removed)
        .map(|node| node.key)
        .collect()
}

/// A sub-assembly's part of its main Assembly's approved spec diff, as the main's Yard Log gives
/// it (the Feature "Accept a sub-assembly's part in its main"): the part, the commit at which the
/// main's view of that spec diff was pinned, and the person's approval of it, by which the
/// sub-assembly's gate spec approved passes once its own view holds the part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken<'a> {
    pub part: Part<'a>,
    /// The commit of the pinned view, where it recorded one.
    pub commit: Option<&'a str>,
    pub accepted: Accepted,
}

/// Why a main Assembly's Yard Log gives a sub-assembly no part.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Untaken {
    #[error("the main Assembly on `{branch}` holds no task that names this sub-assembly")]
    Untasked { branch: String },
    #[error(
        "the person has not approved the main Assembly's spec diff on `{branch}`, or sent the main \
         back since: the sub-assembly takes its part once they approve it at the main's Specify"
    )]
    Unapproved { branch: String },
    #[error(
        "the main Assembly's approved spec diff on `{branch}` gives the sub-assembly {number} no \
         part"
    )]
    Unparted { branch: String, number: u32 },
}

/// The part of the sub-assembly whose Yard Log is `sub` in the approved spec diff of its main
/// Assembly, whose Yard Log is `main`: the part the main's task for it names by its number.
///
/// # Errors
///
/// `main` holds no task that names the sub-assembly, the gate spec approved of `main` does not
/// stand passed, or its spec diff gives the sub-assembly no part.
pub fn taken<'a>(main: &'a YardLog, sub: &YardLog) -> Result<Taken<'a>, Untaken> {
    let branch = || main.root.branch.clone();
    let task = (sub.root.parent.and_then(|parent| parent.task))
        .and_then(|task| main.block(task))
        .and_then(|(_, block)| match &block.current().body {
            Body::Task(task) => task.sub_assembly.as_ref(),
            _ => None,
        });
    let number = task
        .ok_or_else(|| Untaken::Untasked { branch: branch() })?
        .number;
    let gate = GateId::parse(SPEC_APPROVED).expect("a gate's id");
    let (block, response) =
        gates::passing(main, &gate).ok_or_else(|| Untaken::Unapproved { branch: branch() })?;
    let pin = (main
        .assembly()
        .into_iter()
        .flat_map(|assembly| &assembly.pins))
    .max_by_key(|pin| (pin.act.at, pin.act.revision));
    let part = (approved(main, &BTreeSet::new()).into_iter())
        .flat_map(|parts| parts.subs)
        .find(|part| part.number == number)
        .ok_or_else(|| Untaken::Unparted {
            branch: branch(),
            number,
        })?;
    Ok(Taken {
        part,
        commit: pin.and_then(|pin| pin.commit.as_deref()),
        accepted: Accepted {
            main: main.root.key,
            block: block.key,
            approval: response.key,
            act: response.act.clone(),
            channel: response.channel,
        },
    })
}

/// Each node of the part of the sub-assembly `number` of the main Assembly whose Yard Log is
/// `log` that a task serving `serves` leaves out: one that neither it nor a node above it names,
/// and beneath which the part holds no node or one left out. A decision of the part, and a node
/// the spec diff removes, which no task can name, are left to the task's work. None before a spec
/// diff is approved.
#[must_use]
pub fn unserved<'a>(log: &'a YardLog, number: u32, serves: &[Key]) -> Vec<Touched<'a>> {
    let Some(approved) = Approved::of(log) else {
        return Vec::new();
    };
    let parts = of(
        approved.report,
        approved.answer,
        approved.split,
        &BTreeSet::new(),
        &BTreeSet::new(),
    );
    let Some(part) = parts.subs.iter().find(|part| part.number == number) else {
        return Vec::new();
    };
    let among: Vec<Touched<'a>> = (part.nodes.iter().copied())
        .filter(|node| node.kind != "decision" && node.touch != Touch::Removed)
        .collect();
    let named = serves.iter().copied().collect();
    Change::of(approved.report).uncounted_among(&among, &named)
}

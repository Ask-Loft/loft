//! The parts of a main Assembly's spec diff (the Feature "Split the work into sub-assemblies"):
//! what each sub-assembly of its split carries into the base, and what stays with the main. A
//! sub-assembly's part holds each node of the spec diff that the answer to the intent names under
//! an aim the sub-assembly meets, and each beneath such a node; then, until no more come, each
//! node the spec diff adds that a node of the part references or holds beneath it. A node named
//! under the aims of two sub-assemblies is in the part of each. The main's own part holds each
//! node of the spec diff in no sub-assembly's part, and the part of each sub-assembly whose task
//! the main dropped, but for the nodes the base already holds. A sub-assembly takes its part,
//! with the state root its main pinned and the person's approval, from its main (`taken`). Once
//! the main's revised spec diff is approved, each part is compared with the part the spec diff
//! approved before gave, by the two reports and by the content of each node in the two pinned
//! states, which the caller reads where it finds them (`revised`).

use std::collections::{BTreeMap, BTreeSet};

use super::answered::{Change, Touch, Touched};
use super::gates;
use crate::actor::act::Time;
use crate::log::{Block, Version, YardLog, order};
use crate::query::spec_view;
use crate::record::answer::{Answer, Met};
use crate::record::assembly::{Accepted, Pin};
use crate::record::body::{Body, TaskState};
use crate::record::datum::Datum;
use crate::record::intent::{Intent, SubPlan};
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
    of_change(&Change::of(report), answer, split, dropped, settled)
}

/// The parts of the spec diff whose report gave `change`, as [`of`] gives them, for a caller that
/// reads the report once for more than its parts.
pub(crate) fn of_change<'a>(
    change: &Change<'a>,
    answer: &Answer,
    split: &'a [SubPlan],
    dropped: &BTreeSet<u32>,
    settled: &BTreeSet<Key>,
) -> Parts<'a> {
    let mut brought = BTreeSet::new();
    let subs: Vec<Part<'a>> = (1..)
        .zip(split)
        .map(|(number, planned): (u32, &SubPlan)| Part {
            number,
            name: planned.name.as_deref(),
            dropped: dropped.contains(&number),
            nodes: change.part(&named(answer, planned), &mut brought),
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

/// The nodes `answer` names under the aims the sub-assembly `planned` meets.
fn named(answer: &Answer, planned: &SubPlan) -> BTreeSet<Key> {
    (answer.answers.iter())
        .filter(|met| planned.aims.contains(&met.to))
        .flat_map(|met| met.met_by.iter().copied())
        .collect()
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

/// The report a version of a `spec-change` view recorded, where it is one.
#[must_use]
pub(crate) fn report(version: &Version) -> Option<&Datum> {
    match &version.body {
        Body::Loft(loft) => Some(&loft.report),
        _ => None,
    }
}

/// What the parts of a main Assembly's approved spec diff are taken from: the report of the view
/// a pin of the gate spec approved holds, as the pin pinned it, the answer the person approved
/// with it, and the intent that answer answers, whose split holds a sub-assembly.
struct Approved<'a> {
    report: &'a Datum,
    answer: &'a Answer,
    intent: &'a Intent,
}

impl<'a> Approved<'a> {
    /// What the spec diff the gate spec approved last pinned gives.
    fn of(log: &'a YardLog) -> Option<Self> {
        Self::at(log, gates::latest_pin(log)?)
    }

    /// What the spec diff `pin` holds gives, the view as the pin pinned it.
    fn at(log: &'a YardLog, pin: &Pin) -> Option<Self> {
        let by = (pin.act.at, pin.act.revision);
        let (_, viewed) = gates::pinned_view(log, pin)?;
        let version = approval(log, pin.view, by)?;
        let (Some(report), Body::Approval(approval), Some((_, intent))) = (
            report(viewed),
            &version.body,
            gates::intent_at(log, version),
        ) else {
            return None;
        };
        let Body::Approval(agreed) = &intent.body else {
            return None;
        };
        (!agreed.intent.split.is_empty()).then_some(Self {
            report,
            answer: &approval.answer,
            intent: &agreed.intent,
        })
    }

    /// The parts it gives, with no sub-assembly dropped and no node settled.
    fn parts(&self) -> Parts<'a> {
        of(
            self.report,
            self.answer,
            &self.intent.split,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
    }
}

/// The version of the approval serving spec approved that follows the view `view` in its stage,
/// as the person approved it last by `by`, the time and the revision of a pin.
fn approval(log: &YardLog, view: BlockKey, by: (Time, u64)) -> Option<&Version> {
    let serves = |block: &&Block| {
        gates::served(block).is_some_and(|gate| gate.as_str() == SPEC_APPROVED)
            && spec_view(log, block.key).is_some_and(|(found, _)| found.key == view)
    };
    (log.blocks().filter(serves))
        .filter_map(|block| gates::approval_by(block, by))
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
        &approved.intent.split,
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
/// it (the Feature "Accept a sub-assembly's part in its main"): the part, the state root at which
/// the main's view of that spec diff was pinned, by which the caller finds the commit of the
/// main's branch that holds it, and the person's approval of it, by which the sub-assembly's gate
/// spec approved passes once its own view holds the part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken<'a> {
    pub part: Part<'a>,
    pub state_root: &'a str,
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
/// `main` holds no task that records the sub-assembly as started, the gate spec approved of
/// `main` does not stand passed, or its spec diff gives the sub-assembly no part.
pub fn taken<'a>(main: &'a YardLog, sub: &YardLog) -> Result<Taken<'a>, Untaken> {
    let branch = || main.root.branch.clone();
    let number = number_of(main, sub).ok_or_else(|| Untaken::Untasked { branch: branch() })?;
    let gate = GateId::parse(SPEC_APPROVED).expect("a gate's id");
    let (block, response) =
        gates::passing(main, &gate).ok_or_else(|| Untaken::Unapproved { branch: branch() })?;
    let pin = gates::latest_pin(main).ok_or_else(|| Untaken::Unapproved { branch: branch() })?;
    let part = (approved(main, &BTreeSet::new()).into_iter())
        .flat_map(|parts| parts.subs)
        .find(|part| part.number == number)
        .ok_or_else(|| Untaken::Unparted {
            branch: branch(),
            number,
        })?;
    Ok(Taken {
        part,
        state_root: &pin.state_root,
        accepted: gates::accepted_by(main, block, response),
    })
}

/// The number in the split of the sub-assembly whose Yard Log is `sub`, as the task of its main
/// Assembly, whose Yard Log is `main`, that its root names gives it, where that task records this
/// sub-assembly as the one that started for it: a Yard Log whose start the task never recorded,
/// or one the task no longer names, takes no part.
fn number_of(main: &YardLog, sub: &YardLog) -> Option<u32> {
    let (_, task) = main.block(sub.main_ref()?.task)?;
    let Body::Task(task) = &task.current().body else {
        return None;
    };
    let named = task.sub_assembly.as_ref()?;
    let started = named.started.as_ref()?;
    (started.key == sub.root.key).then_some(named.number)
}

/// The nodes that the answer approved with the last approved spec diff of the main Assembly whose
/// Yard Log is `main` names under the aims that the sub-assembly whose Yard Log is `sub` meets: the
/// sub-assembly's share of its main's answer to the intent (the Feature "Follow the base"). None
/// where the main holds no task that names it, or no spec diff is approved.
#[must_use]
pub fn named_for(main: &YardLog, sub: &YardLog) -> BTreeSet<Key> {
    let (Some(number), Some(approved)) = (number_of(main, sub), Approved::of(main)) else {
        return BTreeSet::new();
    };
    (super::answered::sub(approved.intent, number))
        .map_or_else(BTreeSet::new, |planned| named(approved.answer, planned))
}

/// The answer approved with the last approved spec diff of the main Assembly whose Yard Log is
/// `main`, as the sub-assembly whose Yard Log is `sub` numbers the points of its intent (the
/// Feature "See what a sub-assembly took from its main"): the answer to each aim the split gives it,
/// numbered from 1 in the order of the main's intent, then the answer to each thing the intent
/// keeps, numbered after them, and what the answer leaves open. None where the main holds no task
/// that names it, or no spec diff is approved.
#[must_use]
pub fn answer_for(main: &YardLog, sub: &YardLog) -> Option<Answer> {
    let approved = Approved::of(main)?;
    let planned = super::answered::sub(approved.intent, number_of(main, sub)?)?;
    let mut its = planned.aims.clone();
    its.sort_unstable();
    its.dedup();
    let aims = u32::try_from(approved.intent.aims.len()).ok()?;
    let given = u32::try_from(its.len()).ok()?;
    let numbered = |to: u32| match to.checked_sub(aims) {
        Some(kept) if kept > 0 => Some(given + kept),
        _ => (its.iter().position(|&aim| aim == to)).and_then(|at| u32::try_from(at + 1).ok()),
    };
    let answers = (approved.answer.answers.iter())
        .filter_map(|met| {
            Some(Met {
                to: numbered(met.to)?,
                ..met.clone()
            })
        })
        .collect();
    Some(Answer {
        answers,
        open: approved.answer.open.clone(),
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
    let parts = approved.parts();
    let Some(part) = parts.subs.iter().find(|part| part.number == number) else {
        return Vec::new();
    };
    let among: Vec<Touched<'a>> = (part.nodes.iter().copied())
        .filter(|node| node.kind != "decision" && node.touch != Touch::Removed)
        .collect();
    let named = serves.iter().copied().collect();
    Change::of(approved.report).uncounted_among(&among, &named)
}

/// A node of a sub-assembly's part that the main Assembly's revised spec diff changed (the Feature
/// "Accept a sub-assembly's part in its main"): as the revised spec diff touches it, or, where it
/// left the part, as the spec diff approved before it touched it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revised {
    pub key: Key,
    pub kind: String,
    pub name: String,
    /// What the revised spec diff does to it; none where it left the part.
    pub touch: Option<Touch>,
}

/// What comparing the main Assembly's last two approved spec diffs by the content of their parts'
/// nodes needs, which only git knows: the state root each was pinned at, the one approved before
/// first, by which the caller finds the commit of the main's branch that holds each, and the key
/// of each node of a sub-assembly's part in either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned<'a> {
    pub before: &'a str,
    pub last: &'a str,
    pub keys: BTreeSet<Key>,
}

/// The nodes of [`Pinned::keys`] whose own content differs between the two pinned states, as the
/// caller compared what each node says itself, its children left out; or why it could not.
pub type Contents = Result<BTreeSet<Key>, String>;

/// What the main Assembly's revised spec diff changed in each sub-assembly's part; by default, no
/// part known to have changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revisions {
    /// Each sub-assembly's changed nodes, by its number; none for one whose part is unchanged.
    pub parts: BTreeMap<u32, Vec<Revised>>,
    /// Why the nodes were compared by the two spec diffs' reports alone, where their content was
    /// not compared.
    pub uncompared: Option<String>,
}

/// Each sub-assembly's nodes, by its number, that the spec diff the main Assembly whose Yard Log
/// is `log` approved last changed in its part against the spec diff approved before it: each node
/// the revised part holds otherwise than the earlier one held it, by its kind, its name or what
/// the spec diff does to it, or holds alone, or whose own content `contents` finds changed between
/// the two pinned states, then each node that left the part. A sub-assembly whose part is
/// unchanged gives none. A spec diff that answers an intent with no split gives no sub-assembly a
/// part, so that, approved last, each node of each earlier part left it. None where the main
/// approved its spec diff once only, or neither of the two answers an intent with a split;
/// `contents` is asked only otherwise.
pub fn revised(log: &YardLog, contents: impl FnOnce(&Pinned<'_>) -> Contents) -> Option<Revisions> {
    let pins = gates::pins(log);
    let [.., before, last] = pins[..] else {
        return None;
    };
    let now = Approved::at(log, last).map(|approved| approved.parts());
    let then = Approved::at(log, before).map(|approved| approved.parts());
    if now.is_none() && then.is_none() {
        return None;
    }
    let subs = || (now.iter().chain(then.iter())).flat_map(|parts| &parts.subs);
    let asked = Pinned {
        before: &before.state_root,
        last: &last.state_root,
        keys: (subs().flat_map(|part| &part.nodes))
            .map(|node| node.key)
            .collect(),
    };
    let (differing, uncompared) = match contents(&asked) {
        Ok(differing) => (differing, None),
        Err(why) => (BTreeSet::new(), Some(why)),
    };
    let numbers: BTreeSet<u32> = subs().map(|part| part.number).collect();
    let changed = |number: u32| {
        let (was, is) = (nodes(then.as_ref(), number), nodes(now.as_ref(), number));
        let entered = (is.iter())
            .filter(|node| !was.contains(node) || differing.contains(&node.key))
            .map(|node| {
                let mut revised = revised_node(node);
                revised.touch = Some(node.touch);
                revised
            });
        let left = (was.iter())
            .filter(|node| !is.iter().any(|other| other.key == node.key))
            .map(revised_node);
        entered.chain(left).collect()
    };
    let parts = (numbers.into_iter())
        .map(|number| (number, changed(number)))
        .collect();
    Some(Revisions { parts, uncompared })
}

/// The nodes of the part of the sub-assembly `number` among `parts`, where it has one.
fn nodes<'a>(parts: Option<&Parts<'a>>, number: u32) -> Vec<Touched<'a>> {
    (parts.into_iter().flat_map(|parts| &parts.subs))
        .find(|part| part.number == number)
        .map_or_else(Vec::new, |part| part.nodes.clone())
}

/// `node` as a revised part names it, with no touch: one that left the part.
fn revised_node(node: &Touched<'_>) -> Revised {
    Revised {
        key: node.key,
        kind: node.kind.to_owned(),
        name: node.name.to_owned(),
        touch: None,
    }
}

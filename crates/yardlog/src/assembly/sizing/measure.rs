//! The measure of an Assembly's spec diff (the Feature "Size the work"): the size that the
//! Features, Requirements and criteria it adds, changes or removes give by the bounds of each size,
//! which leave out the parts of the code and the tasks, since no spec diff shows them. A main
//! Assembly's spec diff is measured part by part too, each sub-assembly's and the main's own,
//! each part taken from the answer of the spec diff as sent by the rule that gives each
//! sub-assembly its part ([`parts::of`]). A sub-assembly's own spec diff is given no measure: its
//! part was measured in its main's spec diff, which the person decided. A measure of L or XL flags
//! the spec diff, as calling for a split where the work holds none and for a change of the split
//! where a part of a main's measures it; the flag refuses nothing, and the person who decides the
//! spec diff keeps the work as it is or sends it back to Order.

use std::collections::BTreeSet;

use super::of_spec;
use crate::assembly::answered::{self, Change, Touched};
use crate::assembly::{gates, parts};
use crate::log::{Version, YardLog};
use crate::record::answer::Answer;
use crate::record::body::{Approval, Body};
use crate::record::datum::Datum;
use crate::record::intent::{Intent, Size, SubPlan};

/// The Features, Requirements and criteria that a spec diff, or a part of it, adds, changes or
/// removes, and the size they measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub size: Size,
    pub features: u32,
    pub requirements: u32,
    pub criteria: u32,
}

impl Measure {
    /// The measure of the touched nodes `nodes`: each Feature, Requirement and criterion counts
    /// once by its own kind and its key, whatever the spec diff does to it, a node of any other
    /// kind not at all, and the size is the smallest whose bounds hold the three figures, else XL.
    #[must_use]
    pub fn of(nodes: &[Touched<'_>]) -> Self {
        Self::of_figures(answered::spec_reach(nodes))
    }

    /// The measure of the Features, Requirements and criteria `figures` gives, in that order.
    fn of_figures(figures: [u32; 3]) -> Self {
        let [features, requirements, criteria] = figures;
        Self {
            size: of_spec(figures),
            features,
            requirements,
            criteria,
        }
    }
}

/// Whose part of a main Assembly's spec diff a part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose<'a> {
    /// A sub-assembly's: its number in the split, from 1, its name and the size the split gives
    /// it, where the split gives them.
    Sub {
        number: u32,
        name: Option<&'a str>,
        planned: Option<Size>,
    },
    /// The main's own: each node in no sub-assembly's part, and the part of each sub-assembly
    /// the main dropped.
    Main,
}

/// One part of a main Assembly's spec diff, with its measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartMeasure<'a> {
    pub whose: Whose<'a>,
    /// What its nodes measure; none for a sub-assembly whose task the main dropped.
    pub measure: Option<Measure>,
}

/// What the measure of a spec diff calls for, where it or a part of it measures L or XL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flag<'a> {
    /// A split of an Assembly that holds none, by the size its spec diff measures.
    Split(Size),
    /// A change of a main Assembly's split, by each part that measures L or XL, with that size,
    /// in the order of the parts.
    ChangeOfSplit(Vec<(Whose<'a>, Size)>),
}

/// The smallest size that calls for a split.
const SPLIT_AT: Size = Size::Large;

/// The measure of an Assembly's spec diff, the size the intent it answers holds, the measure of
/// each part of a main Assembly's spec diff, and what they call for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured<'a> {
    pub whole: Measure,
    /// The size the intent holds, where it holds one.
    pub intent: Option<Size>,
    /// Each sub-assembly's part in the order of the split, then the main's own; none where the
    /// intent holds no split, or no answer follows the spec diff.
    pub parts: Option<Vec<PartMeasure<'a>>>,
    /// A split, where the intent holds none and the whole measures L or XL; a change of the split,
    /// where a part measures L or XL; else none, whatever a main's whole measures, and none where
    /// no intent was ever agreed.
    pub flag: Option<Flag<'a>>,
}

/// The measure of the spec diff whose `spec-change` view recorded `report`, of the Assembly whose
/// Yard Log is `log`, as [`answering`] gives it. Where `approval`, the version of the approval that
/// follows that view, is given, the spec diff answers the intent that approval answers, though a
/// return to Order has unpassed the gate intent agreed since, and its answer gives the parts; else
/// it answers the intent the person agreed last, though such a return has unpassed the gate since,
/// with no parts.
#[must_use]
pub fn of<'a>(
    log: &'a YardLog,
    report: &Datum,
    approval: Option<&Version>,
) -> Option<Measured<'a>> {
    let intent = |found: Option<(_, &'a Version)>| {
        (found.and_then(|(_, agreed)| approved(agreed))).map(|agreed| &agreed.intent)
    };
    let Some((version, sent)) = approval.and_then(|version| Some((version, approved(version)?)))
    else {
        return answering(log, report, intent(gates::last_agreed(log)), None);
    };
    let answer = Some(&sent.answer).filter(|answer| !answer.answers.is_empty());
    answering(log, report, intent(gates::intent_at(log, version)), answer)
}

/// The measure of the spec diff whose `spec-change` view recorded `report`, of the Assembly whose
/// Yard Log is `log`, which answers `intent` where that is known, with its parts as `answer`, the
/// answer that follows that view, names the nodes that meet each aim, where the intent holds a
/// split. None for a sub-assembly. With no intent known, which no intent ever agreed leaves, the
/// spec diff calls for nothing, since nothing says whether the work holds a split. A read does not
/// know what the base holds, so a dropped sub-assembly's part is measured as the main's.
#[must_use]
pub fn answering<'a>(
    log: &YardLog,
    report: &Datum,
    intent: Option<&'a Intent>,
    answer: Option<&Answer>,
) -> Option<Measured<'a>> {
    if log.is_sub_assembly() {
        return None;
    }
    let split = intent.map_or(&[][..], |intent| &intent.split[..]);
    let change = Change::of(report);
    let whole = Measure::of_figures(change.spec_reach());
    let parts =
        (answer.filter(|_| !split.is_empty())).map(|answer| each_part(log, &change, answer, split));
    Some(Measured {
        whole,
        intent: (intent.and_then(|intent| intent.size.as_ref())).map(|sizing| sizing.size),
        flag: intent.and_then(|_| flag(whole, split, parts.as_deref())),
        parts,
    })
}

/// The approval a version of an `approval` block holds, where it is one.
const fn approved(version: &Version) -> Option<&Approval> {
    match &version.body {
        Body::Approval(approval) => Some(approval),
        _ => None,
    }
}

/// Each part of the spec diff whose report gave `change`, of the main Assembly whose Yard Log is
/// `log`, split as `split` says, as `answer` gives them, with its measure.
fn each_part<'a>(
    log: &YardLog,
    change: &Change<'_>,
    answer: &Answer,
    split: &'a [SubPlan],
) -> Vec<PartMeasure<'a>> {
    let given = parts::of_change(
        change,
        answer,
        split,
        &parts::dropped(log),
        &BTreeSet::new(),
    );
    let subs = (given.subs.iter().zip(split)).map(|(part, planned)| PartMeasure {
        whose: Whose::Sub {
            number: part.number,
            name: planned.name.as_deref(),
            planned: planned.size,
        },
        measure: (!part.dropped).then(|| Measure::of(&part.nodes)),
    });
    let main = PartMeasure {
        whose: Whose::Main,
        measure: Some(Measure::of(&given.main)),
    };
    subs.chain([main]).collect()
}

/// What the measure `whole` of a spec diff whose known intent is split as `split` says, and the
/// measures of its `parts` where they are known, call for.
fn flag<'a>(
    whole: Measure,
    split: &[SubPlan],
    parts: Option<&[PartMeasure<'a>]>,
) -> Option<Flag<'a>> {
    if split.is_empty() {
        return (whole.size >= SPLIT_AT).then_some(Flag::Split(whole.size));
    }
    let raised: Vec<(Whose<'a>, Size)> = (parts.into_iter().flatten())
        .filter_map(|part| Some((part.whose, part.measure?.size)))
        .filter(|(_, size)| *size >= SPLIT_AT)
        .collect();
    (!raised.is_empty()).then_some(Flag::ChangeOfSplit(raised))
}

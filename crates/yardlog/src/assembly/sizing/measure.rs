//! The measure of an Assembly's spec diff (the Feature "Size the work"): the size that the
//! Features, Requirements and criteria it adds, changes or removes give by the bounds of each size,
//! which leave out the parts of the code and the tasks, since no spec diff shows them. A main
//! Assembly's spec diff is measured part by part too, each sub-assembly's and the main's own,
//! each part taken from the answer of the spec diff as sent by the rule that gives each
//! sub-assembly its part ([`parts::of`]). A sub-assembly's own spec diff is given no measure: its
//! part was measured in its main's spec diff, which the person decided.

use std::collections::BTreeSet;

use super::of_reach;
use crate::assembly::answered::{self, Touched};
use crate::assembly::{gates, parts};
use crate::log::YardLog;
use crate::record::answer::Answer;
use crate::record::datum::Datum;
use crate::record::intent::{Reach, Size, SubPlan};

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
    /// once by its own kind, a node of any other kind not at all, and the size is the smallest
    /// whose bounds hold the three figures, else XL.
    #[must_use]
    pub fn of(nodes: &[Touched<'_>]) -> Self {
        let [features, requirements, criteria] = answered::spec_reach(nodes);
        let reach = Reach {
            features,
            requirements,
            criteria: Some(criteria),
            parts: 0,
            tasks: 0,
        };
        Self {
            size: of_reach(reach),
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

/// The measure of an Assembly's spec diff, the size its agreed intent holds, and the measure of
/// each part of a main Assembly's spec diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured<'a> {
    pub whole: Measure,
    /// The size the agreed intent holds, where it holds one.
    pub intent: Option<Size>,
    /// Each sub-assembly's part in the order of the split, then the main's own; none where the
    /// agreed intent holds no split, or no answer follows the spec diff.
    pub parts: Option<Vec<PartMeasure<'a>>>,
}

/// The measure of the spec diff whose `spec-change` view recorded `report`, of the Assembly whose
/// Yard Log is `log`, with its parts as `answer`, the answer of the approval that follows that
/// view where one does, names the nodes that meet each aim. None for a sub-assembly. A read does
/// not know what the base holds, so a dropped sub-assembly's part is measured as the main's.
#[must_use]
pub fn of<'a>(
    log: &'a YardLog,
    report: &'a Datum,
    answer: Option<&Answer>,
) -> Option<Measured<'a>> {
    if log.is_sub_assembly() {
        return None;
    }
    let intent = gates::agreed(log);
    let split = intent.map_or(&[][..], |intent| &intent.split[..]);
    let parts = (answer.filter(|_| !split.is_empty())).map(|answer| {
        let given = parts::of(
            report,
            answer,
            split,
            &parts::dropped(log),
            &BTreeSet::new(),
        );
        let subs =
            (given.subs.iter().zip(split)).map(|(part, planned): (_, &SubPlan)| PartMeasure {
                whose: Whose::Sub {
                    number: part.number,
                    name: part.name,
                    planned: planned.size,
                },
                measure: (!part.dropped).then(|| Measure::of(&part.nodes)),
            });
        let main = PartMeasure {
            whose: Whose::Main,
            measure: Some(Measure::of(&given.main)),
        };
        subs.chain([main]).collect()
    });
    Some(Measured {
        whole: Measure::of(&answered::touched(report)),
        intent: intent
            .and_then(|intent| intent.size.as_ref())
            .map(|sizing| sizing.size),
        parts,
    })
}

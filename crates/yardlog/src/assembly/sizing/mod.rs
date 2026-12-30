//! The size of a piece of work (the Feature "Size the work"): the bounds of each size, set by
//! hand, in the Features, Requirements, criteria, parts of the code and tasks a work reaches and in
//! the days from its start to its merge; the size a reach gives and the size a number of days falls
//! in; and the size of the work, which comes from history where at least [`HISTORY`] shipped
//! Assemblies of a like reach are known, and from its reach where fewer are. What each shipped
//! Assembly took, which history sizes by, is [`shipped`]'s. Once Specify writes the spec diff,
//! [`measure`] gives the size its own nodes measure.

pub mod measure;
pub mod shipped;

use crate::record::intent::{Reach, Size, SizeSource};
use shipped::Shipped;

/// The bounds of a size: the most of each figure a work of that size reaches, and the most days
/// it takes from its start to its merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub size: Size,
    pub reach: Reach,
    pub days: u64,
}

/// The bounds of each size but the last, from the smallest: XL is all that lies beyond L.
pub const BOUNDS: [Bounds; 3] = [
    bounds(Size::Small, [1, 4, 18, 1, 4], 1),
    bounds(Size::Medium, [3, 12, 54, 2, 10], 3),
    bounds(Size::Large, [6, 30, 135, 4, 20], 7),
];

/// The fewest shipped Assemblies of a like reach whose days give the work's size.
pub const HISTORY: usize = 3;

/// The bounds of `size`: at most the Features, Requirements, criteria, parts and tasks `figures`
/// gives, in that order, and at most `days`.
const fn bounds(size: Size, figures: [u32; 5], days: u64) -> Bounds {
    let [features, requirements, criteria, parts, tasks] = figures;
    Bounds {
        size,
        reach: Reach {
            features,
            requirements,
            criteria: Some(criteria),
            parts,
            tasks,
        },
        days,
    }
}

/// The criteria `reach` counts: none where it holds none, as a reach an earlier `loft` recorded
/// without them.
const fn criteria(reach: Reach) -> u32 {
    match reach.criteria {
        Some(criteria) => criteria,
        None => 0,
    }
}

impl Bounds {
    /// Whether these bounds hold each of the five figures of `reach`, a reach that holds no
    /// criteria held as one of none.
    #[must_use]
    pub const fn holds(&self, reach: Reach) -> bool {
        reach.features <= self.reach.features
            && reach.requirements <= self.reach.requirements
            && criteria(reach) <= criteria(self.reach)
            && reach.parts <= self.reach.parts
            && reach.tasks <= self.reach.tasks
    }
}

/// The smallest size whose bounds `fits` says yes to, else XL.
fn smallest(fits: impl Fn(&Bounds) -> bool) -> Size {
    BOUNDS
        .iter()
        .find(|bounds| fits(bounds))
        .map_or(Size::ExtraLarge, |bounds| bounds.size)
}

/// The size `reach` gives: the smallest whose bounds hold each of its five figures, else XL.
#[must_use]
pub fn of_reach(reach: Reach) -> Size {
    smallest(|bounds| bounds.holds(reach))
}

/// The size the Features, Requirements and criteria `figures` give, in that order, by the bounds
/// of those three alone: the smallest whose bounds hold each of them, else XL.
fn of_spec(figures: [u32; 3]) -> Size {
    let [features, requirements, criteria_given] = figures;
    smallest(|bounds| {
        features <= bounds.reach.features
            && requirements <= bounds.reach.requirements
            && criteria_given <= criteria(bounds.reach)
    })
}

/// The size `days` from start to merge fall in: the smallest whose bound of days holds them,
/// else XL.
#[must_use]
pub fn of_days(days: u64) -> Size {
    smallest(|bounds| days <= bounds.days)
}

/// The size of a piece of work, where it came from, the size its reach alone gives, and the
/// shipped Assemblies it compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate<'a> {
    pub size: Size,
    pub source: SizeSource,
    /// The size the work's reach alone gives.
    pub reach_size: Size,
    /// Each shipped Assembly whose own reach gives the size the work's reach gives, in the order
    /// given; a main Assembly is none of them.
    pub compared: Vec<&'a Shipped>,
}

/// The size of the work whose reach is `reach`, by the shipped Assemblies `shipped`: those whose
/// own reach gives the size the work's reach gives are compared, a main Assembly left out, since
/// its sub-assemblies count for it. Where at least [`HISTORY`] are compared, the size is the one
/// their median days from start to merge fall in, from history; else the size the reach gives.
#[must_use]
pub fn size(reach: Reach, shipped: &[Shipped]) -> Estimate<'_> {
    let reach_size = of_reach(reach);
    let compared: Vec<&Shipped> = (shipped.iter())
        .filter(|assembly| !assembly.main && of_reach(assembly.reach) == reach_size)
        .collect();
    let (size, source) = if compared.len() >= HISTORY {
        (of_median(&compared), SizeSource::History)
    } else {
        (reach_size, SizeSource::Reach)
    };
    Estimate {
        size,
        source,
        reach_size,
        compared,
    }
}

/// The size the median of the days of `compared` falls in. The median of an even count is the
/// mean of its two middle values, held to each bound as twice that mean against twice the bound,
/// so that no rounding moves it across one.
fn of_median(compared: &[&Shipped]) -> Size {
    let mut days: Vec<u64> = compared.iter().map(|assembly| assembly.days).collect();
    days.sort_unstable();
    let middle = days.len() / 2;
    let twice = match (days.len().is_multiple_of(2), middle) {
        (true, 1..) => days[middle - 1].saturating_add(days[middle]),
        _ => days.get(middle).map_or(0, |days| days.saturating_mul(2)),
    };
    smallest(|bounds| twice <= bounds.days.saturating_mul(2))
}

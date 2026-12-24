//! How the work an intent holds is sized: each size but XL has bounds of reach and of days, the
//! reach alone gives the smallest size whose bounds hold it, and where at least three shipped
//! Assemblies of a like reach are known, the size is the one their median days fall in.

use yardlog::YardLogKey;
use yardlog::assembly::sizing::shipped::Shipped;
use yardlog::assembly::sizing::{BOUNDS, HISTORY, of_days, of_reach, size};
use yardlog::record::intent::{Reach, Size, SizeSource};

use crate::common::at;

/// A reach of the four figures `figures` gives, in order.
fn reach(figures: [u32; 4]) -> Reach {
    let [features, requirements, parts, tasks] = figures;
    Reach {
        features,
        requirements,
        parts,
        tasks,
    }
}

/// A shipped Assembly of reach `figures` that took `days` from its start to its merge, a main one
/// where `main`.
fn shipped(figures: [u32; 4], days: u64, main: bool) -> Shipped {
    Shipped {
        key: YardLogKey::mint(),
        name: format!("{days} days"),
        size: None,
        reach: reach(figures),
        days,
        at_work: 0,
        cycles: 5,
        tokens: 0,
        main,
        started_at: at(0),
        merged_at: at(days * 86_400),
    }
}

/// A reach of size M by its bounds.
const MEDIUM: [u32; 4] = [2, 6, 2, 5];

/// The shipped Assemblies of reach M that took each of `days`.
fn medium(days: &[u64]) -> Vec<Shipped> {
    days.iter()
        .map(|days| shipped(MEDIUM, *days, false))
        .collect()
}

#[test]
fn the_bounds_of_s_m_and_l_hold_their_features_requirements_parts_tasks_and_days() {
    let bounds: Vec<_> = (BOUNDS.iter())
        .map(|bounds| {
            let reach = bounds.reach;
            let figures = [reach.features, reach.requirements, reach.parts, reach.tasks];
            (bounds.size, figures, bounds.days)
        })
        .collect();
    assert_eq!(
        bounds,
        [
            (Size::Small, [1, 4, 1, 4], 1),
            (Size::Medium, [3, 12, 2, 10], 3),
            (Size::Large, [6, 30, 4, 20], 7),
        ]
    );
    for (figures, expected) in [
        ([0, 0, 0, 0], Size::Small),
        ([1, 4, 1, 4], Size::Small),
        ([2, 4, 1, 4], Size::Medium),
        ([1, 5, 1, 4], Size::Medium),
        ([1, 4, 2, 4], Size::Medium),
        ([1, 4, 1, 5], Size::Medium),
        ([3, 12, 2, 10], Size::Medium),
        ([3, 12, 3, 10], Size::Large),
        ([6, 30, 4, 20], Size::Large),
        ([7, 0, 0, 0], Size::ExtraLarge),
        ([0, 31, 0, 0], Size::ExtraLarge),
        ([0, 0, 5, 0], Size::ExtraLarge),
        ([0, 0, 0, 21], Size::ExtraLarge),
    ] {
        assert_eq!(of_reach(reach(figures)), expected, "{figures:?}");
    }
    for (days, expected) in [
        (0, Size::Small),
        (1, Size::Small),
        (2, Size::Medium),
        (3, Size::Medium),
        (4, Size::Large),
        (7, Size::Large),
        (8, Size::ExtraLarge),
    ] {
        assert_eq!(of_days(days), expected, "{days}");
    }
}

#[test]
fn where_three_shipped_assemblies_of_a_like_reach_are_known_the_size_is_where_their_median_falls() {
    assert_eq!(HISTORY, 3);
    let mut known = medium(&[1, 5, 9]);
    // Of another reach, and so not compared: its days would move the median.
    known.push(shipped([1, 1, 1, 1], 1, false));
    let estimate = size(reach(MEDIUM), &known);
    assert_eq!(
        (estimate.size, estimate.source, estimate.reach_size),
        (Size::Large, SizeSource::History, Size::Medium)
    );
    let compared: Vec<_> = estimate.compared.iter().map(|each| each.days).collect();
    assert_eq!(compared, [1, 5, 9]);
    // Of an even count, the median is the mean of the two middle days: 2 and 4 give 3, an M,
    // and 2 and 5 give 3.5, an L.
    let even = medium(&[9, 2, 1, 4]);
    assert_eq!(size(reach(MEDIUM), &even).size, Size::Medium);
    let even = medium(&[9, 2, 1, 5]);
    assert_eq!(size(reach(MEDIUM), &even).size, Size::Large);
    let quick = medium(&[1, 1, 3]);
    let estimate = size(reach(MEDIUM), &quick);
    assert_eq!(
        (estimate.size, estimate.source),
        (Size::Small, SizeSource::History)
    );
}

#[test]
fn where_fewer_than_three_are_known_the_size_is_the_smallest_whose_bounds_hold_each_figure() {
    let known = medium(&[8, 9]);
    let estimate = size(reach(MEDIUM), &known);
    assert_eq!(
        (estimate.size, estimate.source, estimate.reach_size),
        (Size::Medium, SizeSource::Reach, Size::Medium)
    );
    assert_eq!(estimate.compared.len(), 2, "each one known is still named");
    let estimate = size(reach([7, 0, 0, 0]), &[]);
    assert_eq!(
        (estimate.size, estimate.source),
        (Size::ExtraLarge, SizeSource::Reach)
    );
    assert_eq!(estimate.compared.len(), 0);
}

#[test]
fn a_main_assembly_is_not_compared_and_each_of_its_sub_assemblies_is() {
    let mut known = medium(&[8, 8]);
    known.push(shipped(MEDIUM, 20, true));
    let estimate = size(reach(MEDIUM), &known);
    assert_eq!(
        estimate.source,
        SizeSource::Reach,
        "two sub-assemblies, and their main"
    );
    assert!(estimate.compared.iter().all(|each| !each.main));
    known.push(shipped(MEDIUM, 8, false));
    let estimate = size(reach(MEDIUM), &known);
    assert_eq!(
        (estimate.size, estimate.source),
        (Size::ExtraLarge, SizeSource::History)
    );
    assert_eq!(estimate.compared.len(), 3);
}

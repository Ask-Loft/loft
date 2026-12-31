//! What a monitoring binding has to agree on with the target of its Quality Attribute: the
//! readings that each aggregation takes, for `each` by the kind of the target's band, and the
//! units of a target that agree with each unit of a measure.

use loftspec::base::content::attributes::{BandKind, QualityAggregation};
use loftspec::base::monitoring::{ReadingName, Unit};

/// The names of the readings that `aggregation` takes under a band of the kind `band`.
fn taken(aggregation: QualityAggregation, band: BandKind) -> Vec<&'static str> {
    let readings = ReadingName::taken_by(aggregation, band).iter();
    readings.map(|reading| reading.as_str()).collect()
}

#[test]
fn each_aggregation_but_each_and_single_takes_the_reading_of_its_own_name_under_any_band() {
    for aggregation in QualityAggregation::ALL {
        let own = match aggregation {
            QualityAggregation::Each | QualityAggregation::Single => continue,
            QualityAggregation::Mean => vec!["mean", "share", "share_over"],
            _ => vec![aggregation.as_str()],
        };
        for band in BandKind::ALL {
            assert_eq!(taken(*aggregation, *band), own, "{}", band.as_str());
        }
    }
}

#[test]
fn each_takes_the_largest_value_the_smallest_one_or_both_by_the_bounds_of_its_band() {
    let each = |band| taken(QualityAggregation::Each, band);
    assert_eq!(each(BandKind::AtMost), ["maximum"]);
    assert_eq!(each(BandKind::AtLeast), ["minimum"]);
    assert_eq!(each(BandKind::Exactly), ["maximum", "minimum"]);
    assert_eq!(each(BandKind::Between), ["maximum", "minimum"]);
}

#[test]
fn single_takes_no_reading() {
    for band in BandKind::ALL {
        let none: [&str; 0] = [];
        assert_eq!(taken(QualityAggregation::Single, *band), none);
    }
}

/// The units that the Format lists for a measure in milliseconds, in bytes and in cents.
const LISTED: [(Unit, &[&str]); 3] = [
    (Unit::Milliseconds, &["ms", "s", "min", "h"]),
    (Unit::Bytes, &["bytes", "KiB", "MiB", "GiB"]),
    (Unit::Cents, &["cents"]),
];

#[test]
fn a_measure_agrees_with_the_units_that_the_format_lists_for_its_own_and_with_no_other() {
    let every: Vec<&str> = LISTED
        .iter()
        .flat_map(|(_, units)| *units)
        .copied()
        .collect();
    let others = ["%", "seconds", "MS", "TiB", "kB", "cent", "rows", ""];
    for (measure, units) in LISTED {
        assert_eq!(measure.target_units(), units);
        for unit in every.iter().chain(&others) {
            let agrees = measure.agrees_with(unit);
            assert_eq!(agrees, units.contains(unit), "{measure:?} and `{unit}`");
        }
    }
}

#[test]
fn a_measure_that_counts_agrees_with_every_unit_but_a_percentage_and_those_of_the_others() {
    assert_eq!(Unit::Count.target_units(), [""; 0]);
    for unit in ["rows", "searches", "count", "seconds", "TiB", "dollars"] {
        assert!(Unit::Count.agrees_with(unit), "{unit}");
    }
    let listed = LISTED.iter().flat_map(|(_, units)| *units);
    for unit in listed.chain(&["%"]) {
        assert!(!Unit::Count.agrees_with(unit), "{unit}");
    }
}

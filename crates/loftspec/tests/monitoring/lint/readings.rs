//! The reading of a monitoring binding (`V2-017`): one that the aggregation of its Quality
//! Attribute takes, for `each` under the kind of its band.

use loftspec::base::content::attributes::{BandKind, QualityAggregation, QualityBand};
use loftspec::base::monitoring::ReadingName;
use loftspec::inspect::lint::{RuleId, Severity};
use loftspec::model::document::Document;

use super::{LATENCY, applies_with, at_most, document, found, latency, reading, reported, target};
use crate::common::check::lint::{of, severity};
use crate::common::merge::with;

/// [`document`](super::document) whose latency is aggregated as `aggregation` in `band`.
fn aggregated(aggregation: QualityAggregation, band: QualityBand) -> Document {
    latency(|attribute| target(attribute, aggregation, band, "s"))
}

/// A band of the kind `kind`.
fn band(kind: BandKind) -> QualityBand {
    let [lower, value, upper] = ["1", "2", "3"].map(str::to_owned);
    match kind {
        BandKind::AtMost => QualityBand::AtMost { upper },
        BandKind::AtLeast => QualityBand::AtLeast { lower },
        BandKind::Exactly => QualityBand::Exactly { value },
        BandKind::Between => QualityBand::Between { lower, upper },
    }
}

#[test]
fn a_reading_that_the_aggregation_does_not_take_is_reported_at_the_reading() {
    let marked = applies_with("reading: p95", "reading: ^mean");
    let message = "The aggregation `p95` takes the reading `p95`, not `mean`.";
    reported(&document(), &marked, &[(RuleId::V2017, message)]);
}

#[test]
fn the_finding_names_each_reading_that_the_aggregation_takes() {
    let marked = applies_with("reading: p95", "reading: ^median");
    let mean = aggregated(QualityAggregation::Mean, at_most("2"));
    let message = "The aggregation `mean` takes the reading `mean`, `share` or `share_over`, not \
                   `median`.";
    reported(&mean, &marked, &[(RuleId::V2017, message)]);
    let between = aggregated(QualityAggregation::Each, band(BandKind::Between));
    let message = "The aggregation `each` under a band of the kind `between` takes the reading \
                   `maximum` or `minimum`, not `median`.";
    reported(&between, &marked, &[(RuleId::V2017, message)]);
    let least = aggregated(QualityAggregation::Each, band(BandKind::AtLeast));
    let message = "The aggregation `each` under a band of the kind `at_least` takes the reading \
                   `minimum`, not `median`.";
    reported(&least, &marked, &[(RuleId::V2017, message)]);
}

#[test]
fn a_reading_is_reported_exactly_where_the_aggregation_does_not_take_it() {
    let aggregations = QualityAggregation::ALL.iter();
    for aggregation in aggregations.filter(|one| **one != QualityAggregation::Single) {
        for kind in BandKind::ALL {
            let document = aggregated(*aggregation, band(*kind));
            for name in ReadingName::ALL {
                let found = found(&document, &reading(*name, "duration_ms"));
                let taken = ReadingName::taken_by(*aggregation, *kind).contains(name);
                let count = of(&found, RuleId::V2017).len();
                assert_eq!(
                    count,
                    usize::from(!taken),
                    "{aggregation:?} {kind:?} {name:?}"
                );
            }
        }
    }
}

#[test]
fn a_reading_is_not_judged_where_the_binding_names_no_quality_attribute() {
    let nowhere = "qualityAttribute: ^00000000-0000-7000-8000-0000000003e7";
    let marked = with(
        super::APPLIES,
        &[(LATENCY, nowhere), ("reading: p95", "reading: mean")],
    );
    let message = "No Quality Attribute of the document has this key.";
    reported(&document(), &marked, &[(RuleId::V2015, message)]);
}

#[test]
fn no_reading_of_a_quality_attribute_aggregated_as_single_is_judged() {
    let single = aggregated(QualityAggregation::Single, at_most("2"));
    for name in ReadingName::ALL {
        let found = found(&single, &reading(*name, "duration_ms"));
        assert_eq!(of(&found, RuleId::V2017), Vec::<&_>::new(), "{name:?}");
        assert_eq!(of(&found, RuleId::V2015).len(), 1, "{name:?}");
    }
}

#[test]
fn a_reading_that_the_aggregation_does_not_take_is_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2017), Severity::Warning);
}

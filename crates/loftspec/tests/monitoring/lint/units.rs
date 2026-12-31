//! The unit of the number that a monitoring binding gives (`V2-018`): it agrees with the unit of
//! its Quality Attribute's target, a measure's by the end of its name and a share's as `%`.

use loftspec::base::content::attributes::QualityAggregation;
use loftspec::base::monitoring::{MeasureName, ReadingName};
use loftspec::inspect::lint::{RuleId, Severity};
use loftspec::model::document::Document;

use super::{
    APPLIES, LATENCY, applies_with, at_most, document, found, latency, reading, reported, target,
};
use crate::common::check::lint::{of, severity};
use crate::common::merge::with;

/// [`document`](super::document) whose latency has a target in `unit`.
fn in_unit(unit: &str) -> Document {
    latency(|attribute| unit.clone_into(&mut attribute.target.unit))
}

#[test]
fn a_measure_in_a_unit_that_does_not_agree_with_the_targets_is_reported_at_the_measure() {
    let marked = applies_with("measure: duration_ms", "measure: ^response_bytes");
    let message = "The target is in `s`, and a measure in `_bytes` agrees with `bytes`, `KiB`, \
                   `MiB` and `GiB` alone.";
    reported(&document(), &marked, &[(RuleId::V2018, message)]);
}

#[test]
fn the_units_of_a_target_are_compared_as_they_are_written() {
    let marked = applies_with("measure: duration_ms", "measure: ^duration_ms");
    for unit in ["seconds", "MS"] {
        let message = format!(
            "The target is in `{unit}`, and a measure in `_ms` agrees with `ms`, `s`, `min` and \
             `h` alone."
        );
        reported(&in_unit(unit), &marked, &[(RuleId::V2018, &message)]);
    }
}

#[test]
fn the_finding_says_what_a_measure_of_money_or_of_things_agrees_with() {
    let marked = applies_with("measure: duration_ms", "measure: ^price_cents");
    let message =
        "The target is in `dollars`, and a measure in `_cents` agrees with `cents` alone.";
    reported(&in_unit("dollars"), &marked, &[(RuleId::V2018, message)]);
    let marked = applies_with("measure: duration_ms", "measure: ^rows_count");
    let message = "The target is in `ms`, and a measure in `_count` agrees with the name of what \
                   it counts, such as `rows`.";
    reported(&in_unit("ms"), &marked, &[(RuleId::V2018, message)]);
}

#[test]
fn a_character_of_the_unit_that_does_not_show_is_written_as_its_code_point() {
    let marked = applies_with("measure: duration_ms", "measure: ^duration_ms");
    let units = [
        ("ms\u{200b}", "ms\\u{200b}"),
        ("ms\u{fe0f}", "ms\\u{fe0f}"),
        ("ms\n", "ms\\n"),
        ("\u{b5}s", "\u{b5}s"),
    ];
    for (unit, shown) in units {
        let message = format!(
            "The target is in `{shown}`, and a measure in `_ms` agrees with `ms`, `s`, `min` and \
             `h` alone."
        );
        reported(&in_unit(unit), &marked, &[(RuleId::V2018, &message)]);
    }
}

#[test]
fn a_target_in_percent_is_told_what_gives_one_and_where_its_aggregation_does_not_take_that() {
    let gives = "The target is in `%`, which the readings `share` and `share_over` alone give";
    let marked = applies_with("measure: duration_ms", "measure: ^duration_ms");
    let mean = marked.replacen("reading: p95", "reading: mean", 1);
    let averaged =
        latency(|attribute| target(attribute, QualityAggregation::Mean, at_most("2"), "%"));
    reported(&averaged, &mean, &[(RuleId::V2018, &format!("{gives}."))]);
    let message = format!("{gives}, and the aggregation `p95` takes neither.");
    reported(&in_unit("%"), &marked, &[(RuleId::V2018, &message)]);
}

#[test]
fn a_share_under_a_target_in_another_unit_is_reported_at_the_reading() {
    let mean = latency(|attribute| target(attribute, QualityAggregation::Mean, at_most("2"), "s"));
    for name in [ReadingName::Share, ReadingName::ShareOver] {
        let name_of = name.as_str();
        let marked = reading(name, "duration_ms").replacen(
            &format!("reading: {name_of}"),
            &format!("reading: ^{name_of}"),
            1,
        );
        let message = format!("The target is in `s`, and the reading `{name_of}` gives `%`.");
        reported(&mean, &marked, &[(RuleId::V2018, &message)]);
    }
}

/// Whether a target in `unit` agrees with the number that the reading `name` gives of `measure`.
fn agrees(name: ReadingName, measure: &str, unit: &str) -> bool {
    match name {
        ReadingName::Share | ReadingName::ShareOver => unit == "%",
        _ => MeasureName::parse(measure)
            .unwrap()
            .unit()
            .agrees_with(unit),
    }
}

#[test]
fn a_unit_is_reported_exactly_where_the_number_does_not_agree_with_it() {
    let units = [
        "%", "ms", "s", "min", "h", "bytes", "KiB", "MiB", "GiB", "cents", "rows", "seconds",
    ];
    for unit in units {
        let document = in_unit(unit);
        for measure in ["duration_ms", "response_bytes", "price_cents", "rows_count"] {
            for name in ReadingName::ALL {
                let found = found(&document, &reading(*name, measure));
                let reported = of(&found, RuleId::V2018).len();
                let expected = usize::from(!agrees(*name, measure, unit));
                assert_eq!(reported, expected, "{name:?} of {measure} in `{unit}`");
            }
        }
    }
}

#[test]
fn a_unit_is_not_judged_where_the_binding_names_no_quality_attribute() {
    let nowhere = "qualityAttribute: ^00000000-0000-7000-8000-0000000003e7";
    let marked = with(
        APPLIES,
        &[
            (LATENCY, nowhere),
            ("measure: duration_ms", "measure: response_bytes"),
        ],
    );
    let message = "No Quality Attribute of the document has this key.";
    reported(&document(), &marked, &[(RuleId::V2015, message)]);
}

#[test]
fn no_unit_of_a_quality_attribute_aggregated_as_single_is_judged() {
    let single = latency(|attribute| {
        target(attribute, QualityAggregation::Single, at_most("2"), "rows");
    });
    let found = found(&single, APPLIES);
    assert_eq!(of(&found, RuleId::V2018), Vec::<&_>::new());
    assert_eq!(of(&found, RuleId::V2015).len(), 1);
}

#[test]
fn a_unit_that_does_not_agree_is_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2018), Severity::Warning);
}

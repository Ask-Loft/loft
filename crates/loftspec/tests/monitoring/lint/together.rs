//! How the monitoring bindings of one Quality Attribute go together (`V2-019`): over one window,
//! and, where the aggregation takes both the largest value and the smallest one, with a binding
//! for each. Where they do not, none of them applies.

use loftspec::base::content::attributes::{BandKind, QualityAggregation};
use loftspec::inspect::lint::{RuleId, Severity};
use loftspec::model::document::Document;

use super::{APPLIES, aggregated, at_most, band, document, found, reported};
use crate::common::check::lint::{of, severity};
use crate::common::merge::with;

/// The document whose latency is aggregated as `each` between two bounds.
fn between() -> Document {
    aggregated(QualityAggregation::Each, band(BandKind::Between))
}

/// The declaration of `APPLIES` whose bindings are those of `bindings`, each its name, the digit
/// that ends the key of its Quality Attribute, its reading and its window.
fn bound(bindings: &[[&str; 4]]) -> String {
    let (declares, _) = APPLIES.split_once("  - name: page_latency\n").unwrap();
    let written = bindings.iter().map(|[name, attribute, reading, window]| {
        format!(
            "  - name: {name}\n    qualityAttribute: 00000000-0000-7000-8000-00000000000{attribute}\n    \
             event: http_request\n    reading: {reading}\n    measure: duration_ms\n    window: {window}\n"
        )
    });
    format!("{declares}{}", written.collect::<String>())
}

/// What a finding says of a window `differs` from the first binding's `first`.
fn window(differs: &str, first: &str) -> String {
    format!(
        "The window `{differs}` differs from the `{first}` of `first`, the Quality Attribute's \
         first monitoring binding, so none of its monitoring bindings applies."
    )
}

/// What a finding says of a Quality Attribute without a binding with `reading`.
fn missing(reading: &str) -> String {
    format!(
        "The Quality Attribute needs a monitoring binding with the reading `{reading}` as well, so \
         none of its monitoring bindings applies."
    )
}

#[test]
fn each_window_that_differs_from_the_first_is_reported_at_the_window() {
    let marked = bound(&[
        ["first", "8", "p95", "6h"],
        ["second", "8", "p95", "6h"],
        ["third", "8", "p95", "^24h"],
        ["fourth", "8", "p95", "^1h"],
    ]);
    let messages = [window("24h", "6h"), window("1h", "6h")];
    let expected = messages.each_ref().map(|says| (RuleId::V2019, &**says));
    reported(&document(), &marked, &expected);
}

#[test]
fn bindings_of_two_quality_attributes_may_have_windows_of_their_own() {
    // The two of `APPLIES` read one Quality Attribute each, over 6 and over 24 hours.
    assert!(APPLIES.contains("window: 6h") && APPLIES.contains("window: 24h"));
    reported(&document(), APPLIES, &[]);
}

#[test]
fn a_binding_that_names_something_undeclared_counts_as_it_is_written() {
    let marked = bound(&[["first", "8", "p95", "6h"], ["second", "8", "p95", "^24h"]]);
    let marked = with(&marked, &[("event: http_request", "event: ^page_view")]);
    let undeclared = "The declaration declares no event kind `page_view`.";
    reported(
        &document(),
        &marked,
        &[
            (RuleId::V2016, undeclared),
            (RuleId::V2019, &window("24h", "6h")),
        ],
    );
    let pair = bound(&[
        ["first", "8", "maximum", "6h"],
        ["second", "8", "minimum", "6h"],
    ]);
    let pair = with(&pair, &[("event: http_request", "event: ^page_view")]);
    reported(&between(), &pair, &[(RuleId::V2016, undeclared)]);
}

#[test]
fn a_reading_that_the_quality_attribute_lacks_is_reported_once_at_the_other_one() {
    for (has, lacks) in [("maximum", "minimum"), ("minimum", "maximum")] {
        let marked = bound(&[
            ["first", "8", &format!("^{has}"), "6h"],
            ["second", "8", has, "6h"],
        ]);
        let expected = [(RuleId::V2019, &*missing(lacks))];
        reported(&between(), &marked, &expected);
    }
}

#[test]
fn a_missing_reading_is_reported_at_the_first_binding_that_has_the_other_one() {
    let marked = bound(&[
        ["first", "8", "^p95", "6h"],
        ["second", "8", "^maximum", "6h"],
    ]);
    let refused = "The aggregation `each` under a band of the kind `between` takes the reading \
                   `maximum` or `minimum`, not `p95`.";
    let expected = [
        (RuleId::V2017, refused),
        (RuleId::V2019, &*missing("minimum")),
    ];
    reported(&between(), &marked, &expected);
}

#[test]
fn a_quality_attribute_with_both_readings_over_one_window_raises_no_finding() {
    let both = bound(&[
        ["first", "8", "maximum", "6h"],
        ["second", "8", "minimum", "6h"],
    ]);
    reported(&between(), &both, &[]);
}

#[test]
fn a_reading_is_missing_only_where_the_aggregation_takes_both_and_has_one() {
    let each = |kind| aggregated(QualityAggregation::Each, band(kind));
    let lone = |document: &Document, reading: &str| {
        let found = found(document, &bound(&[["first", "8", reading, "6h"]]));
        of(&found, RuleId::V2019).len()
    };
    assert_eq!(lone(&each(BandKind::Exactly), "maximum"), 1);
    assert_eq!(lone(&each(BandKind::AtMost), "maximum"), 0);
    assert_eq!(lone(&each(BandKind::AtLeast), "minimum"), 0);
    // A reading that is neither of the two is a fault of its own, and asks for no other binding.
    assert_eq!(lone(&between(), "p95"), 0);
}

#[test]
fn bindings_that_name_no_quality_attribute_of_the_document_are_not_judged_together() {
    let text = bound(&[
        ["first", "7", "maximum", "6h"],
        ["second", "7", "maximum", "24h"],
    ]);
    let found = found(&document(), &text);
    let rules: Vec<RuleId> = found.iter().map(|finding| finding.rule).collect();
    assert_eq!(rules, [RuleId::V2015, RuleId::V2015]);
}

#[test]
fn bindings_of_a_quality_attribute_aggregated_as_single_are_not_judged_together() {
    let single = aggregated(QualityAggregation::Single, at_most("2"));
    let text = bound(&[
        ["first", "8", "maximum", "6h"],
        ["second", "8", "maximum", "24h"],
    ]);
    let found = found(&single, &text);
    let rules: Vec<RuleId> = found.iter().map(|finding| finding.rule).collect();
    assert_eq!(rules, [RuleId::V2015, RuleId::V2015]);
}

#[test]
fn bindings_that_do_not_go_together_are_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2019), Severity::Warning);
}

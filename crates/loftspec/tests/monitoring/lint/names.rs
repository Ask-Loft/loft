//! The names a monitoring binding gives (`V2-016`): each is one that its declaration declares, for
//! the binding's own event kind where it is a measure's or a dimension's, and once more than one
//! event source is declared, the binding names those it reads.

use loftspec::base::content::attributes::QualityAggregation;
use loftspec::base::monitoring::ReadingName;
use loftspec::inspect::lint::{RuleId, Severity};

use super::{
    APPLIES, TWO_SOURCES, applies_with, at_most, document, latency, reading, reported, target,
};
use crate::common::check::lint::severity;
use crate::common::merge::with;

/// Asserts that [`APPLIES`] with `edits`, whose `^`s mark the findings, raises there one `V2-016`
/// finding for each of `messages` and no other finding.
#[track_caller]
fn undeclared(edits: &[(&str, &str)], messages: &[&str]) {
    let expected: Vec<_> = messages.iter().map(|says| (RuleId::V2016, *says)).collect();
    reported(&document(), &with(APPLIES, edits), &expected);
}

#[test]
fn an_event_that_no_event_kind_has_as_its_name_is_reported_at_the_name() {
    undeclared(
        &[("event: search", "event: ^serch")],
        &["The declaration declares no event kind `serch`."],
    );
}

#[test]
fn an_undeclared_event_raises_no_finding_for_the_measure_and_the_dimensions_beside_it() {
    let edits = [
        ("event: http_request", "event: ^page_view"),
        ("measure: duration_ms", "measure: load_ms"),
        ("dimension: route", "dimension: page"),
    ];
    undeclared(
        &edits,
        &["The declaration declares no event kind `page_view`."],
    );
}

#[test]
fn a_measure_that_the_event_kind_does_not_declare_is_reported_at_the_name() {
    undeclared(
        &[("measure: duration_ms", "measure: ^durration_ms")],
        &["The event kind `http_request` declares no measure `durration_ms`."],
    );
}

#[test]
fn a_measure_that_a_share_is_counted_over_is_reported_as_one_whose_values_are_combined() {
    let percent = latency(|attribute| {
        target(attribute, QualityAggregation::Mean, at_most("2"), "%");
    });
    let marked = reading(ReadingName::ShareOver, "^load_ms");
    let message = "The event kind `http_request` declares no measure `load_ms`.";
    reported(&percent, &marked, &[(RuleId::V2016, message)]);
}

#[test]
fn a_dimension_that_the_event_kind_does_not_declare_is_reported_in_each_entry_that_names_one() {
    let edits = [
        ("dimension: route", "dimension: ^rout"),
        ("dimension: status", "dimension: ^stauts"),
        ("dimension: outcome", "dimension: ^outcom"),
    ];
    undeclared(
        &edits,
        &[
            "The event kind `http_request` declares no dimension `rout`.",
            "The event kind `http_request` declares no dimension `stauts`.",
            "The event kind `search` declares no dimension `outcom`.",
        ],
    );
}

#[test]
fn a_measure_or_a_dimension_of_another_event_kind_alone_is_reported() {
    let measure = [
        ("event: http_request", "event: search"),
        ("measure: duration_ms", "measure: ^duration_ms"),
        ("dimension: route", "dimension: ^route"),
        ("dimension: status", "dimension: outcome"),
    ];
    undeclared(
        &measure,
        &[
            "The event kind `search` declares no measure `duration_ms`.",
            "The event kind `search` declares no dimension `route`.",
        ],
    );
}

#[test]
fn a_free_text_is_no_dimension_and_the_finding_says_so() {
    undeclared(
        &[("dimension: outcome", "dimension: ^text")],
        &[
            "The event kind `search` declares no dimension `text`: its `text: true` is a free text, \
             by which no monitoring binding chooses events.",
        ],
    );
    // Where the events carry none, `text` is a name like any other.
    undeclared(
        &[
            ("    text: true\n", ""),
            ("dimension: outcome", "dimension: ^text"),
        ],
        &["The event kind `search` declares no dimension `text`."],
    );
}

#[test]
fn each_source_that_the_declaration_does_not_declare_is_reported_beside_a_declared_one() {
    let sources = "    window: 6h\n    sources:\n      - ^shelf\n      - shelf-server\n      - \
                   ^shelf-worker\n";
    undeclared(
        &[("    window: 6h\n", sources)],
        &[
            "The declaration declares no event source `shelf`.",
            "The declaration declares no event source `shelf-worker`.",
        ],
    );
}

const NAMES_NONE: &str = "The declaration declares more than one event source, and the monitoring \
                          binding names none of them in `sources`.";

#[test]
fn a_binding_that_names_no_source_is_reported_where_it_begins_once_two_are_declared() {
    let edits = [
        TWO_SOURCES,
        ("  - name: page_latency\n", "  - ^name: page_latency\n"),
        (
            "  - name: failed_searches\n",
            "  - ^name: failed_searches\n",
        ),
    ];
    undeclared(&edits, &[NAMES_NONE, NAMES_NONE]);
}

#[test]
fn a_binding_that_names_one_of_two_sources_is_not_reported() {
    let named = "    window: 6h\n    sources:\n      - shelf-worker\n";
    let edits = [
        TWO_SOURCES,
        ("    window: 6h\n", named),
        (
            "  - name: failed_searches\n",
            "  - ^name: failed_searches\n",
        ),
    ];
    undeclared(&edits, &[NAMES_NONE]);
}

#[test]
fn a_binding_that_names_the_one_source_declared_is_not_reported() {
    let named = "    window: 6h\n    sources:\n      - shelf-server\n";
    reported(&document(), &applies_with("    window: 6h\n", named), &[]);
}

#[test]
fn a_binding_that_names_what_is_not_declared_is_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2016), Severity::Warning);
}

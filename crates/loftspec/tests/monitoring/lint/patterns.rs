//! A listed value that looks like a pattern and is none (`V2-020`): each character that looks like
//! `x` is taken for one, and whitespace at either end or a character without a width for nothing.
//! The binding applies, and the value stands for itself.

use loftspec::inspect::lint::{RuleId, Severity};

use super::{applies_with, document, found, reported};
use crate::common::check::lint::severity;

/// [`APPLIES`](super::APPLIES) whose `page_latency` lists `value`, in quotes as the file escapes
/// it, marked where it stands.
fn listing(value: &str) -> String {
    applies_with("          - 2xx\n", &format!("          - ^\"{value}\"\n"))
}

/// What a finding says of a value it shows as `shown`, which looks like the pattern `like`.
fn likeness(shown: &str, like: &str) -> String {
    format!(
        "The value `{shown}` looks like the pattern `{like}` and is none, so it stands for itself \
         alone."
    )
}

/// Asserts that the listed `value` raises one `V2-020` finding, at the value, that names the
/// pattern `like` and shows the value as `shown`.
#[track_caller]
fn looks_like(value: &str, like: &str, shown: &str) {
    let expected = [(RuleId::V2020, &*likeness(shown, like))];
    reported(&document(), &listing(value), &expected);
}

/// Asserts that the listed `value` raises no finding.
#[track_caller]
fn is_left(value: &str) {
    let text = listing(value).replace('^', "");
    assert_eq!(found(&document(), &text), [], "{value:?}");
}

#[test]
fn a_value_with_another_character_for_x_is_reported_at_the_value() {
    looks_like("5XX", "5xx", "5XX");
    looks_like("5Xx", "5xx", "5Xx");
    looks_like("5\u{d7}\u{d7}", "5xx", "5\\u{d7}\\u{d7}");
    looks_like("5\u{425}\u{425}", "5xx", "5\\u{425}\\u{425}");
    looks_like("40\u{445}", "40x", "40\\u{445}");
    // The list of look-alikes is closed, and the Greek chi is not on it.
    is_left("5\u{3a7}\u{3a7}");
    is_left("5\u{3c7}\u{3c7}");
}

#[test]
fn each_value_of_a_list_is_judged_in_reads_and_in_counts_alike() {
    let marked = applies_with(
        "          - 2xx\n",
        "          - 2xx\n          - ^4XX\n          - 503\n          - ^5XX\n",
    );
    let (four, five) = (likeness("4XX", "4xx"), likeness("5XX", "5xx"));
    let expected = [(RuleId::V2020, &*four), (RuleId::V2020, &*five)];
    reported(&document(), &marked, &expected);
    let marked = applies_with("          - failed\n", "          - ^5XX\n");
    reported(&document(), &marked, &[(RuleId::V2020, &five)]);
    // Under `not`, a value that no event has would match every one.
    let marked = applies_with(
        "          - health\n",
        "          - health\n          - ^5XX\n",
    );
    reported(&document(), &marked, &[(RuleId::V2020, &five)]);
}

#[test]
fn whitespace_at_either_end_is_left_out_of_the_comparison_and_a_space_within_is_not() {
    looks_like("5xx ", "5xx", "5xx ");
    looks_like(" 5xx", "5xx", " 5xx");
    looks_like("5XX\\t", "5xx", "5XX\\t");
    looks_like("\u{a0}5xx", "5xx", "\\u{a0}5xx");
    is_left("5 xx");
}

#[test]
fn a_character_without_a_width_is_left_out_wherever_it_stands() {
    looks_like("5xx\u{200b}", "5xx", "5xx\\u{200b}");
    looks_like("5\u{200b}xx", "5xx", "5\\u{200b}xx");
    looks_like("\u{200e}5xx", "5xx", "\\u{200e}5xx");
    looks_like("5x\u{ad}x", "5xx", "5x\\u{ad}x");
    looks_like("5xx\u{2060}", "5xx", "5xx\\u{2060}");
    // A mark takes no width either: the variation selector of an emoji, an accent.
    looks_like("5xx\u{fe0f}", "5xx", "5xx\\u{fe0f}");
    looks_like("5x\u{301}x", "5xx", "5x\\u{301}x");
    // Out of sight at the end, it also hides the space before it.
    looks_like("5xx \u{200b}", "5xx", "5xx \\u{200b}");
}

#[test]
fn a_pattern_is_not_reported() {
    for value in ["5xx", "40x", "1x2", "1920x1080"] {
        is_left(value);
    }
}

#[test]
fn a_value_that_would_be_no_pattern_either_is_not_reported() {
    let values = [
        "", " ", "503", "503 ", "timeout", "5.x", "5.X", "x", "X", "XX5", "v5XX", "5XXa", "5*",
        "-5XX", "0X1F",
    ];
    for value in values {
        is_left(value);
    }
}

#[test]
fn a_value_that_looks_like_a_pattern_is_a_warning_by_default() {
    assert_eq!(severity(RuleId::V2020), Severity::Warning);
}

//! What a finding about a monitoring binding carries: its own place in the declaration, by which
//! a report orders it, the path from the binding's name to the fault as its term, so that it is
//! told from every other fault, and the key the binding gives, for which it is suppressed.

use loftspec::base::content::attributes::{BandKind, QualityAggregation};
use loftspec::base::monitoring::ReadingName;
use loftspec::codec::{self, Files, read_sited};
use loftspec::inspect::check::{Change, Checked, check, check_against, linted};
use loftspec::inspect::lint::{Finding, LintConfig, RuleId};
use loftspec::model::document::{Companions, Document};

use super::{
    APPLIES, LATENCY, RULES, TWO_SOURCES, aggregated, applies_with, at_most, band, configured,
    document, found, latency, reading,
};
use crate::common::check::lint::keys;
use crate::common::key;
use crate::common::merge::with;
use crate::common::publishing::published;
use crate::common::text::declared;

/// The key that no node carries, as a binding gives it.
const NOWHERE: &str = "qualityAttribute: 00000000-0000-7000-8000-0000000003e7";
/// The Quality Attribute that `failed_searches` reads, as [`APPLIES`] names it.
const FAILURES: &str = "qualityAttribute: 00000000-0000-7000-8000-00000000000a";

/// The tree of [`document`] with the declaration `text`.
fn tree(text: &str) -> Files {
    declared(&codec::write(&document()), Some(text))
}

/// The tree of [`APPLIES`] in which the Quality Attribute that `page_latency` reads is not
/// monitored.
fn unmonitored() -> Files {
    let document = latency(|attribute| attribute.verification_fate = None);
    declared(&codec::write(&document), Some(APPLIES))
}

/// The findings of [`RULES`] among `findings`.
fn of_the_rules(findings: &[Finding]) -> Vec<&Finding> {
    findings
        .iter()
        .filter(|finding| RULES.contains(&finding.rule))
        .collect()
}

/// A monitoring binding for each of these rules, in their order, that the rule alone reports
/// beside those of [`APPLIES`].
const FAULTS: &str = "  - name: of_no_quality_attribute
    qualityAttribute: 00000000-0000-7000-8000-0000000003e7
    event: http_request
    reading: p95
    measure: duration_ms
    window: 6h
  - name: of_no_event_kind
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: page_view
    reading: p95
    measure: duration_ms
    window: 6h
  - name: with_a_reading_it_does_not_take
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: mean
    measure: duration_ms
    window: 6h
  - name: in_a_unit_that_does_not_agree
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: p95
    measure: response_bytes
    window: 6h
  - name: over_another_window
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: p95
    measure: duration_ms
    window: 1h
  - name: with_a_value_that_looks_like_a_pattern
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: p95
    measure: duration_ms
    window: 6h
    reads:
      - dimension: status
        is:
          - 5XX
";

#[test]
fn a_finding_carries_the_path_to_its_fault_and_the_key_that_the_binding_gives() {
    let found = found(&document(), &format!("{APPLIES}{FAULTS}"));
    let carried: Vec<_> = found
        .iter()
        .map(|finding| {
            let term = finding.term.as_deref().unwrap();
            (finding.rule, term, keys(finding))
        })
        .collect();
    let expected = [
        (
            RuleId::V2015,
            "of_no_quality_attribute.qualityAttribute",
            vec![key(0x3e7)],
        ),
        (RuleId::V2016, "of_no_event_kind.event", vec![key(8)]),
        (
            RuleId::V2017,
            "with_a_reading_it_does_not_take.reading",
            vec![key(8)],
        ),
        (
            RuleId::V2018,
            "in_a_unit_that_does_not_agree.measure",
            vec![key(8)],
        ),
        (RuleId::V2019, "over_another_window.window", vec![key(8)]),
        (
            RuleId::V2020,
            "with_a_value_that_looks_like_a_pattern.reads.status.5XX",
            vec![key(8)],
        ),
    ];
    assert_eq!(carried, expected);
    assert_eq!(expected.map(|(rule, ..)| rule), RULES);
}

/// The term of each finding that the declaration `text` raises over `document`.
#[track_caller]
fn terms(document: &Document, text: &str) -> Vec<String> {
    let found = found(document, text).into_iter();
    found.map(|finding| finding.term.unwrap()).collect()
}

#[test]
fn a_finding_names_the_field_at_fault_also_where_the_binding_leaves_it_out() {
    let misspelled = applies_with("measure: duration_ms", "measure: load_ms");
    assert_eq!(terms(&document(), &misspelled), ["page_latency.measure"]);
    let none_named = with(APPLIES, &[TWO_SOURCES]);
    assert_eq!(
        terms(&document(), &none_named),
        ["page_latency.sources", "failed_searches.sources"]
    );
    // A share is at fault in its reading, both for its unit and where the other reading is missing.
    let mean = aggregated(QualityAggregation::Mean, at_most("2"));
    let share = reading(ReadingName::Share, "duration_ms");
    assert_eq!(terms(&mean, &share), ["page_latency.reading"]);
    let between = aggregated(QualityAggregation::Each, band(BandKind::Between));
    let largest = reading(ReadingName::Maximum, "duration_ms");
    assert_eq!(terms(&between, &largest), ["page_latency.reading"]);
}

#[test]
fn a_finding_about_an_entry_of_a_list_names_the_entry_last() {
    let sources = "    window: 6h\n    sources:\n      - shelf\n      - shelf-worker.eu_1\n";
    let values = "          - 2XX\n          - \"5xx\u{200b}\"\n";
    let edits = [
        ("    window: 6h\n", sources),
        ("dimension: route", "dimension: rout"),
        ("          - 2xx\n", values),
        ("dimension: outcome", "dimension: outcom"),
        ("          - failed\n", "          - 5XX\n"),
    ];
    assert_eq!(
        terms(&document(), &with(APPLIES, &edits)),
        [
            "page_latency.sources.shelf",
            "page_latency.sources.shelf-worker.eu_1",
            "page_latency.reads.rout",
            "page_latency.reads.status.2XX",
            "page_latency.reads.status.5xx\\u{200b}",
            "failed_searches.counts.outcom",
            "failed_searches.counts.outcom.5XX",
        ]
    );
}

#[test]
fn a_finding_stands_in_a_report_at_its_own_line_before_the_place_of_its_quality_attribute() {
    let checked = check(&unmonitored());
    let findings = checked.findings();
    let [finding] = of_the_rules(findings)[..] else {
        panic!("one finding of these rules: {findings:#?}");
    };
    let shown = "spec/berth.yaml:21:23: spec/components/document-model.yaml:17:10: warning \
                 V2-015: The Quality Attribute takes no monitoring binding: its \
                 `verificationFate` is left out, not `monitored`. \
                 `page_latency.qualityAttribute`";
    assert_eq!(finding.to_string(), shown);
    let lines: Vec<String> = findings.iter().map(ToString::to_string).collect();
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(
        lines, sorted,
        "the declaration's file comes before a Product's"
    );
}

#[test]
fn findings_of_one_declaration_are_ordered_by_line_and_not_by_what_they_name() {
    // The Quality Attribute keyed 10 lies in a Product's file, after the Component's that holds
    // the one keyed 8.
    let binding = |n: usize| {
        let attribute = key(if n.is_multiple_of(2) { 10 } else { 8 });
        format!(
            "  - name: binding_{n}\n    qualityAttribute: {attribute}\n    event: page_view\n    \
             reading: p95\n    measure: duration_ms\n    window: 6h\n"
        )
    };
    let bindings: Vec<String> = (0..12).map(binding).collect();
    let (declares, _) = APPLIES.split_once("  - name: page_latency\n").unwrap();
    let checked = check(&tree(&format!("{declares}{}", bindings.concat())));
    let undeclared = checked.findings().iter();
    let undeclared = undeclared.filter(|finding| finding.rule == RuleId::V2016);
    let named: Vec<_> = undeclared.filter_map(|found| found.term.clone()).collect();
    let written: Vec<_> = (0..12).map(|n| format!("binding_{n}.event")).collect();
    assert_eq!(named, written);
}

#[test]
fn a_suppression_for_the_key_that_a_binding_gives_drops_its_finding() {
    let text = applies_with(LATENCY, NOWHERE);
    let suppressing = |key| {
        let yaml = format!(
            "suppressions:\n  - rule: V2-015\n    key: {key}\n    reason: \"Written next.\"\n"
        );
        let config = LintConfig::read(Some(yaml.as_bytes())).unwrap();
        configured(&document(), &text, &config).len()
    };
    assert_eq!(suppressing(key(0x3e7)), 0);
    assert_eq!(suppressing(key(8)), 1);
}

/// The term and the change of each finding of these rules in the tree `after` against the tree
/// `before`, then the term of each that it resolved.
fn compared(before: &Files, after: &Files) -> (Vec<(String, Change)>, Vec<String>) {
    let baselined = check_against(after, before).unwrap();
    let term = |finding: &Finding| finding.term.clone().unwrap();
    let marked = baselined.split.marked(baselined.checked.findings());
    let marked = marked.filter(|(finding, _)| RULES.contains(&finding.rule));
    let changes = marked.map(|(finding, change)| (term(finding), change));
    let resolved = of_the_rules(&baselined.split.resolved).into_iter();
    (changes.collect(), resolved.map(term).collect())
}

/// Asserts that against the declaration `before`, over [`document`], the declaration `after`
/// introduces, keeps and resolves the findings with these terms, each list in the file's order.
#[track_caller]
fn compares(before: &str, after: &str, [introduced, kept, resolved]: [&[&str]; 3]) {
    let (changes, gone) = compared(&tree(before), &tree(after));
    let of = |wanted| {
        let changes = changes.iter().filter(move |(_, change)| *change == wanted);
        changes.map(|(term, _)| &**term).collect::<Vec<_>>()
    };
    assert_eq!(of(Change::Introduced), introduced, "introduced");
    assert_eq!(of(Change::Preexisting), kept, "preexisting");
    assert_eq!(gone, resolved, "resolved");
}

#[test]
fn a_fault_of_one_binding_is_introduced_beside_the_same_fault_of_another() {
    let one = with(APPLIES, &[(LATENCY, NOWHERE)]);
    let both = with(APPLIES, &[(LATENCY, NOWHERE), (FAILURES, NOWHERE)]);
    let (first, second) = (
        "page_latency.qualityAttribute",
        "failed_searches.qualityAttribute",
    );
    compares(&one, &both, [&[second], &[first], &[]]);
}

#[test]
fn a_second_fault_of_a_binding_is_introduced_whether_or_not_the_first_is_put_right() {
    let status = ("dimension: status", "dimension: stauts");
    let route = ("dimension: route", "dimension: rout");
    let [old, new, both] = [&[status][..], &[route], &[route, status]].map(|at| with(APPLIES, at));
    let (stauts, rout) = ("page_latency.reads.stauts", "page_latency.reads.rout");
    compares(&old, &new, [&[rout], &[], &[stauts]]);
    compares(&old, &both, [&[rout], &[stauts], &[]]);
    compares(&both, &old, [&[], &[stauts], &[rout]]);
}

#[test]
fn a_fault_whose_line_alone_moved_is_preexisting() {
    let fault = applies_with(LATENCY, NOWHERE);
    let moved = with(&fault, &[("events:\n", "events:\n  - name: page_view\n")]);
    let line = |text: &str| found(&document(), text)[0].place().cloned();
    assert_ne!(line(&fault), line(&moved));
    compares(
        &fault,
        &moved,
        [&[], &["page_latency.qualityAttribute"], &[]],
    );
}

#[test]
fn each_side_of_a_comparison_judges_its_declaration_by_its_own_document() {
    let (monitored, unmonitored) = (tree(APPLIES), unmonitored());
    let fault = || "page_latency.qualityAttribute".to_owned();
    assert_eq!(
        compared(&monitored, &unmonitored),
        (vec![(fault(), Change::Introduced)], vec![])
    );
    assert_eq!(compared(&monitored, &monitored), (vec![], vec![]));
    assert_eq!(compared(&unmonitored, &monitored), (vec![], vec![fault()]));
}

#[test]
fn a_document_held_in_memory_is_linted_with_the_bytes_of_its_declaration() {
    let text = applies_with(LATENCY, NOWHERE);
    let files = tree(&text);
    let (document, sites) = read_sited(&files).unwrap();
    let beside = |monitoring| Companions {
        lint: None,
        monitoring,
    };
    let found = linted(&document, &sites, beside(Some(text.as_bytes()))).unwrap();
    assert_eq!(of_the_rules(&found).len(), 1);
    assert_eq!(found, check(&files).findings());
    let found = linted(&document, &sites, beside(None)).unwrap();
    assert_eq!(of_the_rules(&found), Vec::<&Finding>::new());
}

#[test]
fn a_tree_whose_bindings_raise_findings_is_checked_without_an_error_and_is_published() {
    let files = tree(&format!("{APPLIES}{FAULTS}"));
    let checked = check(&files);
    let raised: Vec<RuleId> = of_the_rules(checked.findings())
        .iter()
        .map(|finding| finding.rule)
        .collect();
    assert_eq!(raised, RULES);
    assert!(!checked.has_errors(), "{checked:#?}");
    published(&files);
}

#[test]
fn a_declaration_at_fault_leaves_the_errors_and_the_other_findings_of_its_tree_as_they_are() {
    // The Product lists one tag twice, which the validator refuses.
    let mut document = document();
    let tags = &mut document.products[0].details.tags;
    tags.push(tags[0].clone());
    let without = codec::write(&document);
    let read = |files: &Files| match check(files) {
        Checked::Read {
            invalid, findings, ..
        } => (invalid, findings),
        Checked::Unread(errors) => panic!("the tree reads: {errors:#?}"),
    };
    let (invalid, others) = read(&without);
    assert!(!invalid.is_empty() && !others.is_empty());
    let at_fault = declared(&without, Some(&format!("{APPLIES}{FAULTS}")));
    let (beside, mut found) = read(&at_fault);
    assert_eq!(of_the_rules(&found).len(), RULES.len());
    found.retain(|finding| !RULES.contains(&finding.rule));
    assert_eq!((beside, found), (invalid, others));
}

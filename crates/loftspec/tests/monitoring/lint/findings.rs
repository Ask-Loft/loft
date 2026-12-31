//! What a finding about a monitoring binding carries: its own place in the declaration, by which
//! a report orders it, the binding's name as its term and the key the binding gives, so that it is
//! told from a finding of another binding and suppressed for one Quality Attribute.

use loftspec::codec::{self, Files, read_sited};
use loftspec::inspect::check::{Change, Checked, check, check_against, linted, validated};
use loftspec::inspect::lint::{Finding, LintConfig, RuleId};
use loftspec::model::document::Companions;

use super::{APPLIES, LATENCY, RULES, applies_with, configured, document, found};
use crate::common::key;
use crate::common::merge::with;
use crate::common::publishing::publish_after;
use crate::common::text::declared;

/// The key that no node carries, as a binding gives it.
const NOWHERE: &str = "qualityAttribute: 00000000-0000-7000-8000-0000000003e7";
/// The Quality Attribute that `failed_searches` reads, as [`APPLIES`] names it.
const FAILURES: &str = "qualityAttribute: 00000000-0000-7000-8000-00000000000a";

/// The tree of [`document`] with the declaration `text`.
fn tree(text: &str) -> Files {
    declared(&codec::write(&document()), Some(text))
}

/// The findings of `rules` among `findings`.
fn of_the_rules(findings: &[Finding]) -> Vec<&Finding> {
    let mut found: Vec<&Finding> = findings.iter().collect();
    found.retain(|finding| RULES.contains(&finding.rule));
    found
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
fn a_finding_carries_the_name_of_its_binding_and_the_key_that_the_binding_gives() {
    let found = found(&document(), &format!("{APPLIES}{FAULTS}"));
    let carried: Vec<_> = found
        .iter()
        .map(|finding| {
            let keys: Vec<_> = finding.subjects.iter().map(|named| named.key).collect();
            (finding.rule, finding.term.as_deref().unwrap(), keys)
        })
        .collect();
    let expected = [
        (RuleId::V2015, "of_no_quality_attribute", vec![key(0x3e7)]),
        (RuleId::V2016, "of_no_event_kind", vec![key(8)]),
        (
            RuleId::V2017,
            "with_a_reading_it_does_not_take",
            vec![key(8)],
        ),
        (RuleId::V2018, "in_a_unit_that_does_not_agree", vec![key(8)]),
        (RuleId::V2019, "over_another_window", vec![key(8)]),
        (
            RuleId::V2020,
            "with_a_value_that_looks_like_a_pattern",
            vec![key(8)],
        ),
    ];
    assert_eq!(carried, expected);
    assert_eq!(expected.map(|(rule, ..)| rule), RULES);
}

#[test]
fn a_finding_stands_in_a_report_at_its_own_line_before_the_place_of_its_quality_attribute() {
    let mut document = document();
    document.components[0].component.quality_attributes[0].verification_fate = None;
    let files = declared(&codec::write(&document), Some(APPLIES));
    let Checked::Read { findings, .. } = check(&files) else {
        panic!("the tree reads");
    };
    let [finding] = of_the_rules(&findings)[..] else {
        panic!("one finding of these rules: {findings:#?}");
    };
    let shown = "spec/berth.yaml:21:23: spec/components/document-model.yaml:17:10: warning \
                 V2-015: The Quality Attribute takes no monitoring binding: its \
                 `verificationFate` is left out, not `monitored`. `page_latency`";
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
    let written: Vec<_> = (0..12).map(|n| format!("binding_{n}")).collect();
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

/// The change of each finding of these rules in the tree of `after` against that of `before`.
fn changes(before: &Files, after: &Files) -> Vec<(Option<String>, Change)> {
    let baselined = check_against(after, before).unwrap();
    let findings = baselined.checked.findings();
    let marked = baselined.split.marked(findings);
    let marked = marked.filter(|(finding, _)| RULES.contains(&finding.rule));
    marked
        .map(|(finding, change)| (finding.term.clone(), change))
        .collect()
}

#[test]
fn a_fault_of_one_binding_is_introduced_beside_the_same_fault_of_another() {
    let nowhere = |edits: &[(&str, &str)]| tree(&with(APPLIES, edits));
    let one = nowhere(&[(LATENCY, NOWHERE)]);
    let both = nowhere(&[(LATENCY, NOWHERE), (FAILURES, NOWHERE)]);
    let named = |name: &str| Some(name.to_owned());
    assert_eq!(
        changes(&one, &both),
        [
            (named("page_latency"), Change::Preexisting),
            (named("failed_searches"), Change::Introduced),
        ]
    );
}

#[test]
fn each_side_of_a_comparison_judges_its_declaration_by_its_own_document() {
    let mut sampled = document();
    sampled.components[0].component.quality_attributes[0].verification_fate = None;
    let sampled = declared(&codec::write(&sampled), Some(APPLIES));
    let monitored = tree(APPLIES);
    let latency = || Some("page_latency".to_owned());
    assert_eq!(
        changes(&monitored, &sampled),
        [(latency(), Change::Introduced)]
    );
    assert_eq!(changes(&monitored, &monitored), []);
    let back = check_against(&monitored, &sampled).unwrap();
    let resolved = of_the_rules(&back.split.resolved);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].term, latency());
}

#[test]
fn a_document_held_in_memory_is_linted_with_the_bytes_of_its_declaration() {
    let text = applies_with(LATENCY, NOWHERE);
    let (document, sites) = read_sited(&tree(&text)).unwrap();
    let beside = |monitoring| Companions {
        lint: None,
        monitoring,
    };
    let found = linted(&document, &sites, beside(Some(text.as_bytes()))).unwrap();
    assert_eq!(of_the_rules(&found).len(), 1);
    let found = linted(&document, &sites, beside(None)).unwrap();
    assert_eq!(of_the_rules(&found), Vec::<&Finding>::new());
}

#[test]
fn a_tree_whose_bindings_raise_findings_is_valid_and_is_published() {
    let files = tree(&format!("{APPLIES}{FAULTS}"));
    let raised: Vec<RuleId> = of_the_rules(check(&files).findings())
        .iter()
        .map(|finding| finding.rule)
        .collect();
    assert_eq!(raised, RULES);
    let (document, sites) = read_sited(&files).unwrap();
    assert_eq!(validated(&document, &sites), []);
    let (publication, _) = publish_after(&files, None);
    crate::common::publishing::lock(publication);
}

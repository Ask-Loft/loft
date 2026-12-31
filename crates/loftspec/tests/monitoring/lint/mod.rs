//! What keeps a monitoring binding from applying (the Features "Applying a monitoring binding" and
//! "Lint rules of monitoring bindings"): each fault is one finding at its place in the
//! declaration, and a declaration without a fault raises none.

mod attributes;
mod findings;
mod names;
mod patterns;
mod readings;
mod together;
mod units;

use std::collections::BTreeSet;

use loftspec::base::content::attributes::{
    BandKind, QualityAggregation, QualityBand, QualityTarget, VerificationFate,
};
use loftspec::base::monitoring::ReadingName;
use loftspec::codec::{Sites, read_declaration_sited};
use loftspec::inspect::lint::{Finding, LintConfig, RuleId, Version, lint};
use loftspec::model::document::Document;
use loftspec::model::tree::QualityAttribute;

use crate::common::merge::with;
use crate::common::small_document;

/// The rules that read the declaration.
const RULES: [RuleId; 6] = [
    RuleId::V2015,
    RuleId::V2016,
    RuleId::V2017,
    RuleId::V2018,
    RuleId::V2019,
    RuleId::V2020,
];

/// A declaration whose every monitoring binding applies over [`document`].
const APPLIES: &str = "\
sources:
  - name: shelf-server
events:
  - name: http_request
    dimensions:
      - route
      - status
    measures:
      - name: duration_ms
      - name: response_bytes
      - name: price_cents
      - name: rows_count
  - name: search
    dimensions:
      - outcome
    measures:
      - name: results_count
    text: true
bindings:
  - name: page_latency
    qualityAttribute: 00000000-0000-7000-8000-000000000008
    event: http_request
    reading: p95
    measure: duration_ms
    window: 6h
    reads:
      - dimension: route
        not:
          - health
      - dimension: status
        is:
          - 2xx
  - name: failed_searches
    qualityAttribute: 00000000-0000-7000-8000-00000000000a
    event: search
    reading: share
    window: 24h
    counts:
      - dimension: outcome
        is:
          - failed
";

/// The Quality Attribute keyed 8, which `page_latency` reads, as [`APPLIES`] names it.
const LATENCY: &str = "qualityAttribute: 00000000-0000-7000-8000-000000000008";

/// The edit that declares a second event source beside the one of [`APPLIES`], whose bindings name
/// none.
const TWO_SOURCES: (&str, &str) = (
    "  - name: shelf-server\n",
    "  - name: shelf-server\n  - name: shelf-worker\n",
);

/// The small document whose two Quality Attributes, keyed 8 and 10, take the monitoring bindings
/// of [`APPLIES`]: a latency at the 95th percentile in seconds and a share of failures.
fn document() -> Document {
    let mut document = small_document();
    let [latency, failures] = attributes(&mut document);
    latency.verification_fate = Some(VerificationFate::Monitored);
    failures.verification_fate = Some(VerificationFate::Monitored);
    target(failures, QualityAggregation::Mean, at_most("1"), "%");
    document
}

/// The small document's Quality Attributes: its root Component's and its Feature's.
fn attributes(document: &mut Document) -> [&mut QualityAttribute; 2] {
    let feature = &mut document.products[0].feature_groups[0].features[0];
    let component = &mut document.components[0].component;
    [
        &mut component.quality_attributes[0],
        &mut feature.quality_attributes[0],
    ]
}

/// [`document`] with the Quality Attribute that `page_latency` reads changed.
fn latency(change: impl FnOnce(&mut QualityAttribute)) -> Document {
    let mut document = document();
    change(attributes(&mut document)[0]);
    document
}

/// [`document`] whose latency is aggregated as `aggregation` in `band`.
fn aggregated(aggregation: QualityAggregation, band: QualityBand) -> Document {
    latency(|attribute| target(attribute, aggregation, band, "s"))
}

/// Gives `attribute` a target of `aggregation` in `band` and `unit`.
fn target(
    attribute: &mut QualityAttribute,
    aggregation: QualityAggregation,
    band: QualityBand,
    unit: &str,
) {
    attribute.target = QualityTarget {
        aggregation,
        band,
        unit: unit.to_owned(),
        ..attribute.target.clone()
    };
}

fn at_most(upper: &str) -> QualityBand {
    QualityBand::AtMost {
        upper: upper.to_owned(),
    }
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

/// What the rules of the declaration `text` report over `document` under `config`: no two findings
/// of it the same, as a comparison with a base would take them.
#[track_caller]
fn configured(document: &Document, text: &str, config: &LintConfig) -> Vec<Finding> {
    let declaration =
        read_declaration_sited(text.as_bytes()).unwrap_or_else(|error| panic!("{error}\n{text}"));
    let version = Version {
        document,
        sites: &Sites::default(),
        monitoring: Some(&declaration),
    };
    let mut findings = lint(version, config);
    findings.retain(|finding| RULES.contains(&finding.rule));
    let told_apart: BTreeSet<_> = findings.iter().map(Finding::identity).collect();
    assert_eq!(told_apart.len(), findings.len(), "{findings:#?}");
    findings
}

/// What the rules of the declaration `text` report over `document` by default.
#[track_caller]
fn found(document: &Document, text: &str) -> Vec<Finding> {
    configured(document, text, &LintConfig::default())
}

/// Asserts that the declaration `marked`, read without its `^`s, raises over `document` one
/// finding where each `^` stands and no other: in the order of the file, the rule and the message
/// that `expected` gives.
#[track_caller]
fn reported(document: &Document, marked: &str, expected: &[(RuleId, &str)]) {
    let mut places = Vec::new();
    for (index, line) in marked.lines().enumerate() {
        for (nth, (byte, _)) in line.match_indices('^').enumerate() {
            let column = line[..byte].chars().count() + 1 - nth;
            places.push(format!("spec/berth.yaml:{}:{column}", index + 1));
        }
    }
    assert_eq!(places.len(), expected.len(), "a mark for each finding");
    let text = marked.replace('^', "");
    let found = found(document, &text);
    let found: Vec<_> = found
        .iter()
        .map(|finding| {
            let site = finding.site.as_ref().map(ToString::to_string);
            (site.unwrap_or_default(), finding.rule, &*finding.message)
        })
        .collect();
    let expected: Vec<_> = places
        .into_iter()
        .zip(expected)
        .map(|(place, (rule, message))| (place, *rule, *message))
        .collect();
    assert_eq!(found, expected, "{text}");
}

/// [`APPLIES`] with the first `from` replaced by `to`.
#[track_caller]
fn applies_with(from: &str, to: &str) -> String {
    with(APPLIES, &[(from, to)])
}

/// [`APPLIES`] whose `page_latency` has the reading `name` with the fields it needs, `measure` the
/// one it reads.
fn reading(name: ReadingName, measure: &str) -> String {
    let field = |field: &&str| match *field {
        "measure" => format!("    measure: {measure}\n"),
        "threshold" => "    threshold: 500\n".to_owned(),
        "counts" => {
            "    counts:\n      - dimension: status\n        is:\n          - 5xx\n".to_owned()
        }
        other => panic!("say here what a reading's `{other}` is"),
    };
    let fields: String = name.fields().iter().map(field).collect();
    applies_with(
        "    reading: p95\n    measure: duration_ms\n",
        &format!("    reading: {}\n{fields}", name.as_str()),
    )
}

#[test]
fn a_declaration_whose_every_binding_applies_raises_no_finding() {
    reported(&document(), APPLIES, &[]);
}

#[test]
fn a_tree_without_a_declaration_raises_no_finding_of_these_rules() {
    let findings = crate::common::check::lint::findings(&document());
    assert!(
        findings
            .iter()
            .all(|finding| !RULES.contains(&finding.rule))
    );
}

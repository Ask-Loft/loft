//! Linting a document in a test, and reading its findings: shared by the lint suites.

use loftspec::codec::Sites;
use loftspec::identity::Key;
use loftspec::inspect::lint::{Finding, LintConfig, RuleId, Severity, Version, lint};
use loftspec::model::document::Document;
use loftspec::model::tree::Requirement;

/// The keys each finding of `rule` names.
pub fn keys_of(findings: &[Finding], rule: RuleId) -> Vec<Vec<Key>> {
    of(findings, rule).into_iter().map(keys).collect()
}

/// The findings of the default configuration.
pub fn findings(document: &Document) -> Vec<Finding> {
    sited(document, &Sites::default(), &LintConfig::default())
}

/// The findings of the configuration that `yaml` states.
pub fn configured(document: &Document, yaml: &str) -> Vec<Finding> {
    let config = LintConfig::read(Some(yaml.as_bytes())).unwrap();
    sited(document, &Sites::default(), &config)
}

/// The findings of `config` at `sites`, with no monitoring declaration beside the document.
pub fn sited(document: &Document, sites: &Sites, config: &LintConfig) -> Vec<Finding> {
    lint(version(document, sites), config)
}

/// `document` as the linter takes it, with no monitoring declaration beside it.
pub const fn version<'a>(document: &'a Document, sites: &'a Sites) -> Version<'a> {
    Version {
        document,
        sites,
        monitoring: None,
    }
}

/// The findings of `rule`.
pub fn of(findings: &[Finding], rule: RuleId) -> Vec<&Finding> {
    findings
        .iter()
        .filter(|finding| finding.rule == rule)
        .collect()
}

/// The keys a finding names.
pub fn keys(finding: &Finding) -> Vec<Key> {
    finding.subjects.iter().map(|subject| subject.key).collect()
}

/// The default severity of `rule`.
pub fn severity(rule: RuleId) -> Severity {
    LintConfig::default().severity(rule)
}

/// The Requirement a test added after the small document's first, under F-1.
pub fn added(document: &mut Document) -> &mut Requirement {
    &mut document.products[0].feature_groups[0].features[0].requirements[1]
}

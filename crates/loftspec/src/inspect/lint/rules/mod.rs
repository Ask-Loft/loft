//! The rules of the catalog, each a check over the lint context that adds the findings it
//! raises.

mod byte_units;
mod craft;
mod history;
mod interfaces;
mod language;
mod markdown;
mod monitoring;
pub(super) mod names;
mod similarity;
mod structural;
pub(super) mod terms;
mod v2;

pub(super) use language::body_rule;

use super::context::Context;
use super::{LintConfig, Raw};
use crate::codec::SitedDeclaration;

/// Every rule's findings over `context` and the monitoring declaration beside it, where there is
/// one, in the catalog's order of checks.
pub(super) fn check(
    context: &Context<'_>,
    monitoring: Option<&SitedDeclaration>,
    config: &LintConfig,
    raw: &mut Vec<Raw>,
) {
    structural::check(context, raw);
    language::check(context, config, raw);
    terms::check(context, config, raw);
    v2::check(context, raw);
    history::check(context, raw);
    interfaces::check(context, raw);
    craft::check(context, config, raw);
    byte_units::check(context, raw);
    if let Some(declaration) = monitoring {
        monitoring::check(context, declaration, raw);
    }
}

/// What the rules raise before the linter drops the findings of a disabled rule, which shows
/// whether such a rule did its work.
#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::check;
    use crate::base::content::statement::Statement;
    use crate::ids::{DocumentId, FeatureGroupId, FeatureId, ProductId, RequirementId, TermId};
    use crate::inspect::lint::context::Context;
    use crate::inspect::lint::{LintConfig, RuleId};
    use crate::model::document::{Document, TermEntry};
    use crate::model::tree::{Details, Feature, FeatureGroup, Product, Requirement};
    use crate::slug::Slug;

    /// The rules that do no work while disabled.
    const SKIPPED: [RuleId; 7] = [
        RuleId::Lq001,
        RuleId::Lq002,
        RuleId::Lq003,
        RuleId::Lq004,
        RuleId::Lq007,
        RuleId::Lq010,
        RuleId::V2007,
    ];

    /// One Requirement that every rule of [`SKIPPED`] has a finding on, and one term whose alias
    /// `records` is its own name, which `SH-011` reports.
    fn document() -> Document {
        let requirement = Requirement {
            id: Some(RequirementId::mint()),
            statement: Statement::Text("Some fast entry, always, if possible.".to_owned()),
            details: Details::with_body("The writer shall write.\n"),
            criteria: Vec::new(),
        };
        let feature = Feature {
            id: Some(FeatureId::mint()),
            slug: Slug::parse("writing").unwrap(),
            name: "Writing".to_owned(),
            details: Details::default(),
            requirements: vec![requirement],
            quality_attributes: Vec::new(),
        };
        let group = FeatureGroup {
            id: Some(FeatureGroupId::mint()),
            slug: Slug::parse("files").unwrap(),
            name: "Files".to_owned(),
            details: Details::default(),
            features: vec![feature],
            constraints: Vec::new(),
            quality_attributes: Vec::new(),
        };
        let mut document = Document::empty(DocumentId::mint());
        document.products = vec![Product {
            id: Some(ProductId::mint()),
            slug: Slug::parse("store").unwrap(),
            name: "Store".to_owned(),
            details: Details::default(),
            feature_groups: vec![group],
            constraints: Vec::new(),
        }];
        document.terms = vec![TermEntry {
            id: TermId::mint(),
            name: "record".to_owned(),
            definition: "What is kept.".to_owned(),
            aliases: vec!["entry".to_owned(), "records".to_owned()],
        }];
        document
    }

    fn raised(config: &LintConfig) -> BTreeSet<RuleId> {
        let document = document();
        let mut raw = Vec::new();
        check(&Context::new(&document), None, config, &mut raw);
        raw.iter().map(|finding| finding.rule).collect()
    }

    /// The configuration that enables each rule of [`SKIPPED`] but `disabled`.
    fn all_but(disabled: Option<RuleId>) -> LintConfig {
        let rules = SKIPPED.map(|rule| {
            let enabled = Some(rule) != disabled;
            format!("  - rule: {rule}\n    enabled: {enabled}\n")
        });
        LintConfig::read(Some(format!("rules:\n{}", rules.concat()).as_bytes())).unwrap()
    }

    #[test]
    fn a_skipped_rule_raises_nothing_while_disabled_and_every_other_rule_still_does() {
        let all = raised(&all_but(None));
        assert!(all.contains(&RuleId::Sh011), "{all:?}");
        for rule in SKIPPED {
            let mut others = all.clone();
            assert!(others.remove(&rule), "the document does not raise {rule}");
            assert_eq!(raised(&all_but(Some(rule))), others, "{rule} disabled");
        }
    }

    #[test]
    fn absolute_language_and_a_statement_outside_the_forms_raise_nothing_by_default() {
        let mut others = raised(&all_but(None));
        others.remove(&RuleId::Lq004);
        others.remove(&RuleId::Lq007);
        assert_eq!(raised(&LintConfig::default()), others);
    }
}

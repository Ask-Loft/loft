//! The comparer's parts and refusals (Comparing two versions): whether the registries, the
//! term list, the lint configuration, the monitoring declaration and the bindings differ, and the
//! versions it refuses to compare.

use loftspec::compare::diff::{Part, Refusal, Version, Which, compare};
use loftspec::ids::RequirementId;
use loftspec::model::bindings::LabelChange;
use loftspec::model::conflict::{Conflict, ConflictOwner, FieldPath};
use loftspec::model::document::{Companions, Document};
use loftspec::paths::SpecPath;

use crate::common::comparing::{compared, version};
use crate::common::{key, label, small_document, term};

/// The flags of comparing the small document with itself edited by `edit`.
fn flags(edit: impl Fn(&mut Document)) -> [bool; 6] {
    let mut newer = small_document();
    edit(&mut newer);
    let c = compared(&small_document(), &newer);
    [
        Part::Tags,
        Part::Categories,
        Part::Terms,
        Part::LintConfiguration,
        Part::MonitoringDeclaration,
        Part::Bindings,
    ]
    .map(|part| c.differs(part))
}

#[test]
fn tags_and_categories_are_true_exactly_when_their_registries_differ() {
    let tag = flags(|d| d.tags[0].definition.push_str(" More."));
    assert_eq!(tag, [true, false, false, false, false, false]);
    let category = flags(|d| d.categories[0].definition.push_str(" More."));
    assert_eq!(category, [false, true, false, false, false, false]);
}

#[test]
fn terms_are_true_exactly_when_the_term_lists_differ_none_being_an_empty_list() {
    assert_eq!(flags(|_| {}), [false; 6]);
    let added = flags(|d| d.terms.push(term(50, "node", &[])));
    assert_eq!(added, [false, false, true, false, false, false]);
}

/// The parts that differ between two versions of the small document that hold `older` and
/// `newer` beside it.
fn parts(older: Companions<&str>, newer: Companions<&str>) -> Vec<Part> {
    let document = small_document();
    let with = |companions| Version {
        document: &document,
        companions,
    };
    compare(with(older), with(newer)).unwrap().parts
}

/// Checks that `part` alone differs exactly where the texts of a file beside the document
/// differ or one version alone holds it, `beside` giving the companions of a version.
fn differs_with_its_text(part: Part, beside: fn(Option<&'static str>) -> Companions<&'static str>) {
    let (text, other) = (Some("a: b\n"), Some("a: \"b\"\n"));
    for (older, newer, differ) in [
        (None, None, false),
        (text, text, false),
        (text, other, true),
        (None, text, true),
        (text, None, true),
    ] {
        let expected = if differ { vec![part] } else { Vec::new() };
        assert_eq!(parts(beside(older), beside(newer)), expected);
    }
}

#[test]
fn the_lint_configuration_is_true_exactly_when_the_texts_differ_or_one_alone_holds_one() {
    differs_with_its_text(Part::LintConfiguration, |lint| Companions {
        lint,
        monitoring: Some("sources:\n"),
    });
    assert_eq!(Part::LintConfiguration.as_str(), "lintConfiguration");
}

#[test]
fn the_monitoring_declaration_is_true_exactly_when_the_texts_differ_or_one_alone_holds_one() {
    differs_with_its_text(Part::MonitoringDeclaration, |monitoring| Companions {
        lint: Some("rules:\n"),
        monitoring,
    });
    assert_eq!(
        Part::MonitoringDeclaration.as_str(),
        "monitoringDeclaration"
    );
}

#[test]
fn bindings_are_true_exactly_when_a_counter_or_a_binding_field_differs() {
    let alias = flags(|d| {
        d.bindings
            .change(
                RequirementId::new(key(4)),
                LabelChange::AddAlias(label("RQ-7")),
            )
            .unwrap();
    });
    assert_eq!(alias, [false, false, false, false, false, true]);
    let counter = flags(|d| d.counters.raise(label("RQ-9")));
    assert_eq!(counter, [false, false, false, false, false, true]);
}

#[test]
fn a_version_with_a_node_without_a_key_is_refused_naming_the_version_and_the_file() {
    let mut newer = small_document();
    newer.products[0].feature_groups[0].features[0].requirements[0].criteria[0].id = None;
    let refused = compare(version(&small_document()), version(&newer)).unwrap_err();
    let feature = "products/example-product/identity/keys.yaml";
    assert_eq!(
        refused,
        [Refusal::Unkeyed {
            version: Which::Newer,
            path: SpecPath::new(feature),
        }]
    );
    let back = compare(version(&newer), version(&small_document())).unwrap_err();
    assert!(matches!(
        back[0],
        Refusal::Unkeyed {
            version: Which::Older,
            ..
        }
    ));
}

#[test]
fn a_version_with_a_conflict_record_is_refused_naming_the_version_and_the_record_s_key() {
    let mut older = small_document();
    let owner = ConflictOwner::Element(RequirementId::new(key(4)).into());
    older.conflicts.push(Conflict {
        owner,
        field: FieldPath::new("body"),
        base: None,
        ours: None,
        theirs: None,
    });
    let refused = compare(version(&older), version(&small_document())).unwrap_err();
    assert_eq!(
        refused,
        [Refusal::Conflict {
            version: Which::Older,
            owner,
        }]
    );
    assert_eq!(owner.key(), Some(key(4)));
}

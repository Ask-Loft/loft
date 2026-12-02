//! The containment table (F-17) and the canonical traversal of the tree (RQ-160).

use loftspec::kind::{NodeKind, UnknownKind};
use loftspec::model::node::Node;

use crate::common::small_document;

#[test]
fn each_kind_holds_only_the_kinds_the_profile_allows() {
    use NodeKind::{
        Component, Constraint, Criterion, Feature, FeatureGroup, Product, QualityAttribute,
        Requirement,
    };
    assert!(Product.may_contain(FeatureGroup));
    assert!(!Product.may_contain(Feature));
    assert!(FeatureGroup.may_contain(Constraint));
    assert!(FeatureGroup.may_contain(QualityAttribute));
    assert!(Feature.may_contain(QualityAttribute));
    assert!(Component.may_contain(Component));
    assert!(!Requirement.may_contain(Requirement));
    for leaf in [Criterion, Constraint, QualityAttribute] {
        assert!(leaf.child_kinds().is_empty(), "{leaf}");
    }
}

#[test]
fn a_product_holds_constraints_and_no_quality_attribute() {
    use NodeKind::{Constraint, Feature, Product, QualityAttribute, Requirement};
    assert!(Product.may_contain(Constraint));
    assert!(!Product.may_contain(QualityAttribute));
    assert!(!Feature.may_contain(Constraint));
    assert!(!Requirement.may_contain(Constraint));
}

#[test]
fn a_feature_group_holds_quality_attributes_and_a_product_none() {
    use NodeKind::{FeatureGroup, Product, QualityAttribute, Requirement};
    assert!(FeatureGroup.may_contain(QualityAttribute));
    assert!(!Product.may_contain(QualityAttribute));
    assert!(!Requirement.may_contain(QualityAttribute));
}

#[test]
fn every_kind_may_hold_sections() {
    for kind in NodeKind::ALL {
        assert!(kind.may_contain(NodeKind::Section), "{kind}");
    }
}

#[test]
fn children_follow_the_table_then_the_sections() {
    let document = small_document();
    let mut seen = 0;
    for root in &document.products {
        Node::from(root).walk(&mut |node| {
            seen += 1;
            let kinds: Vec<NodeKind> = node.children().iter().map(|child| child.kind()).collect();
            let structural = kinds.iter().take_while(|kind| **kind != NodeKind::Section);
            let mut order = structural.map(|kind| {
                node.kind()
                    .child_kinds()
                    .iter()
                    .position(|allowed| allowed == kind)
                    .expect("a child kind the table allows")
            });
            let mut last = 0;
            assert!(order.all(|position| {
                let ascending = position >= last;
                last = position;
                ascending
            }));
            let first_section = kinds.iter().position(|kind| *kind == NodeKind::Section);
            if let Some(first) = first_section {
                assert!(kinds[first..].iter().all(|kind| *kind == NodeKind::Section));
            }
        });
    }
    assert!(seen > 1);
}

#[test]
fn walk_visits_parents_before_children() {
    let document = small_document();
    let product = &document.products[0];
    let mut kinds = Vec::new();
    Node::from(product).walk(&mut |node| kinds.push(node.kind()));
    assert_eq!(kinds[0], NodeKind::Product);
    assert_eq!(kinds[1], NodeKind::FeatureGroup);
    assert!(kinds.contains(&NodeKind::Criterion));
}

#[test]
fn a_kind_outside_the_closed_set_is_refused_and_each_kind_in_it_parses() {
    assert_eq!(
        "epic".parse::<NodeKind>(),
        Err(UnknownKind("epic".to_owned()))
    );
    assert_eq!(
        "Product".parse::<NodeKind>(),
        Err(UnknownKind("Product".to_owned()))
    );
    for kind in NodeKind::ALL {
        assert_eq!(kind.as_str().parse::<NodeKind>(), Ok(kind));
    }
}

#[test]
fn the_profile_lets_each_kind_hold_exactly_these_kinds() {
    use NodeKind::{
        Component, Constraint, Criterion, Feature, FeatureGroup, Product, QualityAttribute,
        Requirement, Section,
    };
    let allowed: [(NodeKind, &[NodeKind]); 9] = [
        (Product, &[FeatureGroup, Constraint, Section]),
        (
            FeatureGroup,
            &[Feature, Constraint, QualityAttribute, Section],
        ),
        (Feature, &[Requirement, QualityAttribute, Section]),
        (Requirement, &[Criterion, Section]),
        (Criterion, &[Section]),
        (
            Component,
            &[Component, Constraint, QualityAttribute, Section],
        ),
        (Constraint, &[Section]),
        (QualityAttribute, &[Section]),
        (Section, &[Section]),
    ];
    for (parent, children) in allowed {
        for child in NodeKind::ALL {
            assert_eq!(
                parent.may_contain(child),
                children.contains(&child),
                "{child} under {parent}"
            );
        }
    }
}

#[test]
fn an_interface_stands_only_at_the_root() {
    use loftspec::kind::ParentKind;
    assert!(ParentKind::Root.may_contain(NodeKind::Interface));
    for kind in NodeKind::ALL {
        assert!(
            !ParentKind::Node(kind).may_contain(NodeKind::Interface),
            "{kind}"
        );
    }
}

#[test]
fn an_interface_holds_requirements_constraints_and_quality_attributes_in_that_order() {
    use NodeKind::{
        Component, Constraint, Feature, FeatureGroup, Interface, Product, QualityAttribute,
        Requirement,
    };
    assert_eq!(
        Interface.child_kinds(),
        &[Requirement, Constraint, QualityAttribute]
    );
    for kind in [Product, FeatureGroup, Feature, Component, Interface] {
        assert!(!Interface.may_contain(kind), "{kind}");
    }
    assert!(Interface.may_contain(NodeKind::Section));
}

#[test]
fn the_interface_kind_is_named_interface() {
    assert_eq!(NodeKind::Interface.as_str(), "interface");
    assert_eq!("interface".parse::<NodeKind>(), Ok(NodeKind::Interface));
}

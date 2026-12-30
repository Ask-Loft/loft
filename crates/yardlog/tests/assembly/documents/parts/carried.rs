//! What a part carries beside the nodes its aims name: the Constraints of each new Component it is
//! the first part of the split to bring, with what they reference, the Requirements of each
//! Interface its Components provide or require, and each new node a node of its own mentions. A
//! later part holds such a Component without its Constraints, but for one a node of its own
//! references.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::Key;
use yardlog::assembly::parts::{self, Parts};
use yardlog::record::datum::Datum;
use yardlog::record::intent::{Size, SubPlan};

use super::{A, C, Listed, answer, expected, listed};
use yardlog::assembly::answered::Touch;

/// Two Features, a Component they both realize with a Constraint of its own, and an Interface with
/// a Requirement, its criterion and a Constraint.
const READS: &str = "01a1646f-0000-7000-8000-000000000111";
const LENDS: &str = "01a1646f-0000-7000-8000-000000000112";
const CATALOG: &str = "01a1646f-0000-7000-8000-000000000121";
const SMALL: &str = "01a1646f-0000-7000-8000-000000000122";
const LOOKUP: &str = "01a1646f-0000-7000-8000-000000000131";
const ANSWER: &str = "01a1646f-0000-7000-8000-000000000132";
const ANSWERS: &str = "01a1646f-0000-7000-8000-000000000133";
const LIMIT: &str = "01a1646f-0000-7000-8000-000000000134";
/// A decision whose subject is the Component's Constraint.
const IN_MEMORY: &str = "01a1646f-0000-7000-8000-000000000141";

const NODES: [(&str, &str, &str, Option<&str>); 9] = [
    (READS, "feature", "Read a book", None),
    (LENDS, "feature", "Lend a book", None),
    (CATALOG, "component", "Catalog", None),
    (SMALL, "constraint", "It fits in memory", Some(CATALOG)),
    (LOOKUP, "interface", "Lookup", None),
    (ANSWER, "requirement", "Answer a lookup", Some(LOOKUP)),
    (ANSWERS, "criterion", "It answers at once.", Some(ANSWER)),
    (LIMIT, "constraint", "One lookup at a time", Some(LOOKUP)),
    (IN_MEMORY, "decision", "Keep the catalog in memory", None),
];

/// The report of a `spec-change` view whose change touches each node of `touched` as it says, and
/// draws `edges`, each from a node to another with its kind.
fn report(touched: &[(&str, Touch)], edges: &[(&str, &str, &str)]) -> Datum {
    mentioning(touched, edges, &[])
}

/// [`report`], which gives `mentions` beside the edges it draws, each from a node to one its prose
/// refers to by label.
fn mentioning(
    touched: &[(&str, Touch)],
    edges: &[(&str, &str, &str)],
    mentions: &[(&str, &str)],
) -> Datum {
    let listed = |touch: Touch| -> Vec<Value> {
        (touched.iter().filter(|(_, how)| *how == touch))
            .map(|(key, _)| {
                let (_, kind, name, _) = NODES.iter().find(|node| node.0 == *key).unwrap();
                json!({"key": key, "kind": kind, "name": name, "label": null})
            })
            .collect()
    };
    let drawn: Vec<Value> = (NODES.iter())
        .map(|(key, kind, _, parent)| json!({"key": key, "kind": kind, "parent": parent}))
        .collect();
    let edges: Vec<Value> = (edges.iter())
        .map(|(from, to, kind)| json!({"from": from, "to": to, "kind": kind}))
        .collect();
    let mentions: Vec<Value> = (mentions.iter())
        .map(|(from, to)| json!({"from": from, "to": to, "kind": "mentions"}))
        .collect();
    Datum::from(&json!({
        "status": {"base": {"added": listed(A), "changed": listed(C), "removed": []}},
        "graph": {"nodes": drawn, "edges": edges, "mentions": mentions}
    }))
}

/// Each sub-assembly's part and the main's own, of the spec diff `report` as `named` answers an
/// intent split into reading, which meets the first aim, and lending, which meets the second.
fn parted(report: &Datum, named: &[(u32, &[&str])]) -> (Vec<Listed>, Listed) {
    let planned = |name: &str, aim: u32| SubPlan {
        name: Some(name.to_owned()),
        aims: vec![aim],
        size: Some(Size::Medium),
        waits_on: Vec::new(),
        hidden_by: Some("A flag keeps it off.".to_owned()),
    };
    let split = [planned("Reading", 1), planned("Lending", 2)];
    let none = BTreeSet::<Key>::new();
    let Parts { subs, main } = parts::of(report, &answer(named), &split, &BTreeSet::new(), &none);
    (
        subs.iter().map(|part| listed(&part.nodes)).collect(),
        listed(&main),
    )
}

#[test]
fn the_first_part_that_brings_a_new_component_carries_its_constraints_and_a_later_one_does_not() {
    let touched = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    let edges = [(READS, CATALOG, "realizes"), (LENDS, CATALOG, "realizes")];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS])]);
    assert_eq!(subs[0], expected(&[(READS, A), (CATALOG, A), (SMALL, A)]));
    assert_eq!(subs[1], expected(&[(LENDS, A), (CATALOG, A)]));
    assert_eq!(main, []);
}

#[test]
fn a_new_component_only_a_later_part_holds_is_brought_by_that_part_with_its_constraints() {
    let touched = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    let change = report(&touched, &[(LENDS, CATALOG, "realizes")]);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS])]);
    assert_eq!(subs[0], expected(&[(READS, A)]));
    assert_eq!(subs[1], expected(&[(LENDS, A), (CATALOG, A), (SMALL, A)]));
    assert_eq!(main, []);
}

#[test]
fn a_node_a_constraint_the_part_brings_references_comes_with_it() {
    // No edge a `spec-change` view draws starts at a Constraint today; this holds the reach to
    // following one that would.
    let touched = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    let edges = [(READS, CATALOG, "realizes"), (SMALL, LENDS, "mentions")];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS])]);
    let reading = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    assert_eq!(subs[0], expected(&reading));
    assert_eq!(subs[1], expected(&[(LENDS, A)]));
    assert_eq!(main, []);
}

#[test]
fn a_node_another_part_adds_that_a_node_of_the_part_mentions_comes_with_it() {
    // The view draws no `mentions`, and gives them beside the edges it draws.
    let touched = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    let edges = [(READS, CATALOG, "realizes")];
    let change = mentioning(&touched, &edges, &[(SMALL, LENDS)]);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS])]);
    let reading = [(READS, A), (LENDS, A), (CATALOG, A), (SMALL, A)];
    assert_eq!(subs[0], expected(&reading));
    assert_eq!(subs[1], expected(&[(LENDS, A)]));
    assert_eq!(main, []);
}

#[test]
fn a_later_part_holds_a_constraint_brought_before_it_that_a_decision_of_its_own_names() {
    let touched = [
        (READS, A),
        (LENDS, A),
        (CATALOG, A),
        (SMALL, A),
        (IN_MEMORY, A),
    ];
    let edges = [
        (READS, CATALOG, "realizes"),
        (LENDS, CATALOG, "realizes"),
        (IN_MEMORY, SMALL, "subject"),
    ];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS, IN_MEMORY])]);
    assert_eq!(subs[0], expected(&[(READS, A), (CATALOG, A), (SMALL, A)]));
    let lending = [(LENDS, A), (CATALOG, A), (SMALL, A), (IN_MEMORY, A)];
    assert_eq!(subs[1], expected(&lending));
    assert_eq!(main, []);
}

#[test]
fn an_interface_a_component_of_a_part_provides_comes_with_its_requirements_and_their_criteria() {
    let touched = [
        (READS, A),
        (CATALOG, A),
        (ANSWER, A),
        (ANSWERS, A),
        (LIMIT, A),
        (LOOKUP, C),
    ];
    let edges = [(READS, CATALOG, "realizes"), (CATALOG, LOOKUP, "provides")];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[LENDS])]);
    let reading = [
        (READS, A),
        (CATALOG, A),
        (ANSWER, A),
        (ANSWERS, A),
        (LOOKUP, C),
    ];
    assert_eq!(subs[0], expected(&reading));
    assert_eq!(subs[1], []);
    // The Interface's own Constraint is no Requirement of it, and stays with the main.
    assert_eq!(main, expected(&[(LIMIT, A)]));
}

#[test]
fn the_requirements_an_interface_changes_come_with_a_component_that_requires_it() {
    let touched = [(LENDS, C), (CATALOG, C), (ANSWER, C), (ANSWERS, C)];
    let edges = [(CATALOG, LOOKUP, "requires")];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[READS]), (2, &[CATALOG, LENDS])]);
    assert_eq!(subs[0], []);
    let lending = [(LENDS, C), (CATALOG, C), (ANSWER, C), (ANSWERS, C)];
    assert_eq!(subs[1], expected(&lending));
    assert_eq!(main, []);
}

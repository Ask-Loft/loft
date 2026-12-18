//! The terms of a unit: those whose name or an alias occurs in one of its assertions.

use crate::common::{small_document, term};
use crate::compare::review::{criterion_mut, packed, unit};

#[test]
fn a_term_whose_name_or_alias_occurs_in_an_assertion_is_listed_by_name() {
    let mut document = small_document();
    document.terms = vec![
        term(60, "node", &[]),
        term(61, "label", &["tag"]),
        term(62, "entry", &["record"]),
    ];
    let packet = packed(&document, None, None);
    let names: Vec<&str> = unit(&packet, 3)
        .terms
        .iter()
        .map(|term| term.name.as_str())
        .collect();
    assert_eq!(names, ["entry", "node"]);
    let names: Vec<&str> = unit(&packet, 6)
        .terms
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    assert_eq!(names, Vec::<&str>::new());
}

#[test]
fn a_term_is_listed_in_the_singular_or_the_plural_whatever_its_capitals() {
    let mut document = small_document();
    criterion_mut(&mut document).name = "Both statuses of a new entry are kept.".to_owned();
    document.terms = vec![
        term(60, "Entries", &[]),
        term(61, "state", &["status"]),
        term(62, "bulletin", &["news"]),
    ];
    let packet = packed(&document, None, None);
    let listed = unit(&packet, 3).terms.iter();
    let names: Vec<&str> = listed.map(|term| term.name.as_str()).collect();
    assert_eq!(names, ["Entries", "state"]);
}

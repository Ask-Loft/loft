//! The nodes of a spec diff beyond the intent: each node of the change meets a point of the
//! intent or has a decision behind it, itself, through a node above it or through all beneath it.

use serde_json::{Value, json};
use yardlog::YardLog;
use yardlog::assembly::answered::beyond;
use yardlog::record::answer::Answer;
use yardlog::record::body::Body;
use yardlog::record::datum::Datum;

use super::{NODE, answering, specifying, viewed};
use crate::assembly::{facts, faults};
use crate::common::{context, handle, main_agent, recorded};

/// A Feature, its Requirement and two criteria, and another Requirement of it with one.
const FEATURE: &str = "01a1646f-0000-7000-8000-000000000001";
const FIRST: &str = "01a1646f-0000-7000-8000-000000000002";
const HOLDS: &str = "01a1646f-0000-7000-8000-000000000003";
const FITS: &str = "01a1646f-0000-7000-8000-000000000004";
const SECOND: &str = "01a1646f-0000-7000-8000-000000000005";
const LIGHTS: &str = "01a1646f-0000-7000-8000-000000000006";
/// A decision of the specification.
const CHOSEN: &str = "01a1646f-0000-7000-8000-000000000007";

const NODES: [(&str, &str, &str, Option<&str>); 6] = [
    (FEATURE, "feature", "The shelf", None),
    (FIRST, "requirement", "Hold the books", Some(FEATURE)),
    (HOLDS, "criterion", "It holds them all.", Some(FIRST)),
    (FITS, "criterion", "It fits the door.", Some(FIRST)),
    (SECOND, "requirement", "Light the books", Some(FEATURE)),
    (LIGHTS, "criterion", "A lamp lights them.", Some(SECOND)),
];

/// The report of a `spec-change` view whose change adds `added` and removes `removed`.
fn report(added: &[&str], removed: &[&str]) -> Datum {
    let entry = |key: &&str| {
        let (kind, name) = (NODES.iter().find(|node| node.0 == *key))
            .map_or(("decision", "Use oak"), |node| (node.1, node.2));
        json!({"key": key, "kind": kind, "name": name, "label": null})
    };
    let listed = |keys: &[&str]| keys.iter().map(entry).collect::<Vec<Value>>();
    let drawn = (NODES.iter())
        .map(|(key, kind, _, parent)| json!({"key": key, "kind": kind, "parent": parent}))
        .collect::<Vec<Value>>();
    Datum::from(&json!({
        "status": {"base": {"added": listed(added), "changed": [], "removed": listed(removed)}},
        "graph": {"nodes": drawn}
    }))
}

/// An answer whose first point `met_by` meets and whose second says why none does.
fn met(met_by: &[&str]) -> Value {
    answering(&json!({"answers": [{"to": 1, "metBy": met_by},
                                  {"to": 2, "because": "Nothing states the floor."}]}))
}

/// The decision `id` of the agent, which bears on `nodes`.
fn decision(id: &str, nodes: &[&str]) -> Value {
    json!({"id": id, "kind": "decision", "stage": "specify", "title": id,
           "consequence": "The lamp stands on the shelf.", "takenBy": "agent", "bearsOn": nodes})
}

/// `batch` written and sent to an Assembly at Specify whose view records `report`: its Yard Log,
/// or the faults that refuse it.
fn sent(report: &Datum, batch: &[Value]) -> Result<YardLog, Vec<(String, String)>> {
    let mut log = specifying();
    let batch: Vec<Value> = std::iter::once(viewed())
        .chain(batch.iter().cloned())
        .collect();
    let inputs = crate::common::inputs(&Value::Array(batch));
    let reports = (inputs.iter())
        .map(|input| (input.id.clone(), Ok((recorded().0, report.clone()))))
        .collect();
    let sending = yardlog::write::Context {
        send: true,
        ..context(&main_agent(), 5)
    };
    let before = log.clone();
    match yardlog::write::write_with(&mut log, &inputs, &sending, &reports, &facts()) {
        Ok(_) => Ok(log),
        Err(refusal) => {
            assert_eq!(log, before, "a refused batch changed Yard Log");
            Err(faults(&refusal))
        }
    }
}

#[test]
fn a_node_that_meets_no_point_and_that_no_decision_bears_on_is_refused_naming_it() {
    let change = report(&[FIRST, HOLDS, SECOND, LIGHTS], &[]);
    let found = sent(&change, &[met(&[FIRST])]).unwrap_err();
    assert_eq!(found.len(), 1, "{found:?}");
    let (field, message) = &found[0];
    assert_eq!(field, "answers");
    for named in [SECOND, "Light the books", LIGHTS, "`metBy`", "`bearsOn`"] {
        assert!(message.contains(named), "{named}: {message}");
    }
    assert!(!message.contains(HOLDS), "{message}");
    let removed = sent(&report(&[], &[LIGHTS]), &[met(&[FIRST])]).unwrap_err();
    assert!(removed[0].1.contains(LIGHTS), "{removed:?}");
}

#[test]
fn a_decision_of_the_specification_the_change_adds_is_a_node_the_answer_accounts_for() {
    let change = report(&[CHOSEN], &[]);
    let found = sent(&change, &[met(&[NODE])]).unwrap_err();
    assert!(found[0].1.contains("Use oak"), "{found:?}");
    assert!(sent(&change, &[met(&[CHOSEN])]).is_ok());
}

#[test]
fn a_node_beneath_one_that_meets_a_point_or_that_a_decision_bears_on_counts_with_it() {
    let change = report(&[HOLDS, FITS, LIGHTS], &[]);
    assert!(sent(&change, &[met(&[FEATURE])]).is_ok());
    let decided = [decision("lamp", &[SECOND]), met(&[FIRST])];
    assert!(sent(&change, &decided).is_ok());
}

#[test]
fn a_node_whose_changed_nodes_beneath_it_each_count_needs_no_entry_of_its_own() {
    let whole = report(&[FEATURE, FIRST, HOLDS, FITS, SECOND, LIGHTS], &[]);
    let decided = [decision("lamp", &[LIGHTS]), met(&[HOLDS, FITS])];
    assert!(sent(&whole, &decided).is_ok());
    let found = sent(&whole, &[decision("lamp", &[LIGHTS]), met(&[HOLDS])]).unwrap_err();
    for named in [FEATURE, FIRST, FITS] {
        assert!(found[0].1.contains(named), "{named}: {found:?}");
    }
    assert!(!found[0].1.contains(SECOND), "{found:?}");
}

#[test]
fn a_node_the_change_leaves_as_it_is_or_removes_meets_a_point_as_one_it_adds_does() {
    assert!(sent(&report(&[], &[]), &[met(&[NODE])]).is_ok());
    assert!(sent(&report(&[], &[LIGHTS]), &[met(&[LIGHTS])]).is_ok());
}

/// The nodes beyond the intent of the spec diff `log` holds, each with the ids of its decisions.
fn outside(log: &YardLog, report: &Datum) -> Vec<(String, Vec<String>)> {
    let Body::Approval(approval) = &log.find(&handle("spec")).unwrap().current().body else {
        panic!("not an approval");
    };
    (beyond(log, &approval.answer, report).into_iter())
        .map(|found| {
            let decisions = found.decisions.iter().map(|block| block.id.to_string());
            (found.node.to_string(), decisions.collect())
        })
        .collect()
}

#[test]
fn the_nodes_beyond_the_intent_are_given_with_the_decisions_that_bear_on_them() {
    let change = report(&[FEATURE, FIRST, HOLDS, FITS, SECOND, LIGHTS], &[]);
    let batch = [
        decision("lamp", &[SECOND]),
        decision("bulb", &[LIGHTS]),
        decision("door", &[FITS]),
        met(&[HOLDS]),
    ];
    let log = sent(&change, &batch).unwrap();
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        outside(&log, &change),
        [
            (FITS.to_owned(), ids(&["door"])),
            (SECOND.to_owned(), ids(&["lamp", "bulb"])),
        ]
    );
}

#[test]
fn a_decision_on_a_node_above_bears_on_the_node_beyond_the_intent_beneath_it() {
    let change = report(&[HOLDS, LIGHTS], &[]);
    let batch = [decision("lamp", &[SECOND]), met(&[HOLDS])];
    let log = sent(&change, &batch).unwrap();
    assert_eq!(
        outside(&log, &change),
        [(LIGHTS.to_owned(), vec!["lamp".to_owned()])]
    );
}

#[test]
fn a_node_above_one_that_meets_a_point_is_not_beyond_the_intent() {
    let change = report(&[FIRST, HOLDS, FITS], &[]);
    let log = sent(&change, &[met(&[HOLDS, FITS])]).unwrap();
    assert_eq!(outside(&log, &change), []);
    let decided = [decision("door", &[FITS]), met(&[HOLDS])];
    let log = sent(&change, &decided).unwrap();
    let found = outside(&log, &change);
    assert_eq!(found, [(FITS.to_owned(), vec!["door".to_owned()])]);
}

#[test]
fn a_spec_diff_with_no_answer_gives_no_nodes_beyond_the_intent() {
    let change = report(&[FIRST, HOLDS], &[]);
    assert_eq!(beyond(&specifying(), &Answer::default(), &change), []);
}

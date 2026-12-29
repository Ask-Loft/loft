//! The parts of a main Assembly's spec diff: each sub-assembly of its split carries into the base
//! the nodes the answer to the intent names under its aims, those beneath them and the new nodes
//! they need; the main keeps what no sub-assembly's part holds, and the part of a sub-assembly it
//! dropped. The approval of the spec diff gives each sub-assembly a part its own tests can measure.

mod carried;

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::answered::{Touch, Touched};
use yardlog::assembly::parts::{self, Parts};
use yardlog::record::answer::{Answer, Met};
use yardlog::record::body::Verdict;
use yardlog::record::datum::Datum;
use yardlog::record::intent::{Size, SubPlan};
use yardlog::write::back::{Back, back};
use yardlog::{Key, YardLog};

use super::intent::whole;
use crate::assembly::{decide, facts, faults, gated, move_to, send, started};
use crate::common::{at, context, main_agent, recorded};

/// A Feature with a Requirement and its two criteria, another Feature with a Requirement and its
/// criterion, a Component the first Requirement needs and one that Component needs, and a
/// decision of the specification.
pub(super) const SHELF: &str = "01a1646f-0000-7000-8000-000000000011";
pub(super) const HOLD: &str = "01a1646f-0000-7000-8000-000000000012";
pub(super) const HOLDS: &str = "01a1646f-0000-7000-8000-000000000013";
pub(super) const FITS: &str = "01a1646f-0000-7000-8000-000000000014";
pub(super) const DOOR: &str = "01a1646f-0000-7000-8000-000000000021";
pub(super) const OPEN: &str = "01a1646f-0000-7000-8000-000000000022";
pub(super) const OPENS: &str = "01a1646f-0000-7000-8000-000000000023";
const STORE: &str = "01a1646f-0000-7000-8000-000000000031";
const DISK: &str = "01a1646f-0000-7000-8000-000000000032";
pub(super) const OAK: &str = "01a1646f-0000-7000-8000-000000000041";

const NODES: [(&str, &str, &str, Option<&str>); 10] = [
    (SHELF, "feature", "The shelf", None),
    (HOLD, "requirement", "Hold the books", Some(SHELF)),
    (HOLDS, "criterion", "It holds them all.", Some(HOLD)),
    (FITS, "criterion", "It fits the wall.", Some(HOLD)),
    (DOOR, "feature", "The door", None),
    (OPEN, "requirement", "Open the door", Some(DOOR)),
    (OPENS, "criterion", "It opens both ways.", Some(OPEN)),
    (STORE, "component", "Shelf store", None),
    (DISK, "component", "Disk", None),
    (OAK, "decision", "Use oak", None),
];

pub(super) const A: Touch = Touch::Added;
pub(super) const C: Touch = Touch::Changed;
pub(super) const R: Touch = Touch::Removed;

/// The report of a `spec-change` view whose change touches each node of `touched` as it says,
/// and draws `edges`, each from a node to one it references.
pub(super) fn report(touched: &[(&str, Touch)], edges: &[(&str, &str)]) -> Datum {
    let listed = |touch: Touch| -> Vec<Value> {
        (touched.iter().filter(|(_, how)| *how == touch))
            .map(|(key, _)| {
                let (_, kind, name, _) = NODES.iter().find(|node| node.0 == *key).unwrap();
                json!({"key": key, "kind": kind, "name": name, "label": null})
            })
            .collect()
    };
    let drawn: Vec<Value> = (NODES.iter().filter(|node| node.1 != "decision"))
        .map(|(key, kind, _, parent)| json!({"key": key, "kind": kind, "parent": parent}))
        .collect();
    let edges: Vec<Value> = (edges.iter())
        .map(|(from, to)| json!({"from": from, "to": to, "kind": "requires"}))
        .collect();
    Datum::from(&json!({
        "status": {"base": {"added": listed(A), "changed": listed(C), "removed": listed(R)}},
        "graph": {"nodes": drawn, "edges": edges}
    }))
}

fn planned(name: &str, aim: u32) -> SubPlan {
    SubPlan {
        name: Some(name.to_owned()),
        aims: vec![aim],
        size: Some(Size::Medium),
        waits_on: Vec::new(),
        hidden_by: Some("A flag keeps it off.".to_owned()),
    }
}

fn key(text: &str) -> Key {
    Key::parse(text).unwrap()
}

/// The answer that names, for each point, the nodes given with it.
pub(super) fn answer(named: &[(u32, &[&str])]) -> Answer {
    let met = |(to, keys): &(u32, &[&str])| Met {
        to: *to,
        met_by: keys.iter().map(|text| key(text)).collect(),
        because: None,
    };
    Answer {
        answers: named.iter().map(met).collect(),
        open: Vec::new(),
    }
}

/// The nodes of a part, each by its key with what the spec diff does to it.
type Listed = Vec<(String, Touch)>;

/// Each sub-assembly's part with whether it is dropped, and the main's own part.
type Parted = (Vec<(Listed, bool)>, Listed);

fn listed(nodes: &[Touched<'_>]) -> Listed {
    (nodes.iter())
        .map(|node| (node.key.to_string(), node.touch))
        .collect()
}

fn expected(nodes: &[(&str, Touch)]) -> Listed {
    (nodes.iter())
        .map(|(key, touch)| ((*key).to_owned(), *touch))
        .collect()
}

/// The parts of the spec diff `report` as `named` answers an intent split into the shelf, which
/// meets the first aim, and the door, which meets the second: each sub-assembly's, with whether it
/// is dropped, and the main's own.
fn parted(report: &Datum, named: &[(u32, &[&str])], dropped: &[u32], settled: &[&str]) -> Parted {
    let split = [planned("The shelf", 1), planned("The door", 2)];
    let dropped: BTreeSet<u32> = dropped.iter().copied().collect();
    let settled: BTreeSet<Key> = settled.iter().map(|text| key(text)).collect();
    let Parts { subs, main } = parts::of(report, &answer(named), &split, &dropped, &settled);
    let subs = (subs.iter())
        .map(|part| (listed(&part.nodes), part.dropped))
        .collect();
    (subs, listed(&main))
}

#[test]
fn a_node_named_under_an_aim_stands_for_every_node_of_the_spec_diff_beneath_it() {
    let change = report(&[(HOLDS, C), (FITS, C), (OPEN, C), (OPENS, C)], &[]);
    let (subs, main) = parted(&change, &[(1, &[SHELF]), (2, &[DOOR])], &[], &[]);
    assert_eq!(
        subs,
        [
            (expected(&[(HOLDS, C), (FITS, C)]), false),
            (expected(&[(OPEN, C), (OPENS, C)]), false)
        ]
    );
    assert_eq!(main, []);
    let (subs, _) = parted(&change, &[(1, &[HOLDS]), (2, &[OPEN])], &[], &[]);
    assert_eq!(subs[0].0, expected(&[(HOLDS, C)]));
}

#[test]
fn a_node_named_under_the_aims_of_two_sub_assemblies_is_in_the_part_of_each() {
    let change = report(&[(HOLD, C), (HOLDS, C), (OPENS, C)], &[]);
    let (subs, main) = parted(&change, &[(1, &[HOLD]), (2, &[HOLD, OPENS])], &[], &[]);
    assert_eq!(subs[0].0, expected(&[(HOLD, C), (HOLDS, C)]));
    assert_eq!(subs[1].0, expected(&[(HOLD, C), (HOLDS, C), (OPENS, C)]));
    assert_eq!(main, []);
}

#[test]
fn a_node_the_spec_diff_adds_that_a_node_of_a_part_references_or_holds_beneath_it_is_in_the_part() {
    let touched = [
        (SHELF, A),
        (HOLD, A),
        (HOLDS, A),
        (STORE, A),
        (DISK, A),
        (OAK, A),
        (OPENS, C),
    ];
    let edges = [(HOLD, STORE), (STORE, DISK), (HOLDS, OPENS), (OAK, DISK)];
    let change = report(&touched, &edges);
    let (subs, main) = parted(&change, &[(1, &[HOLDS]), (2, &[OPENS, OAK])], &[], &[]);
    // A new Requirement's new Feature comes with it, and so does each new node it needs, but not
    // a node the base holds, as `OPENS` is.
    let shelf = [(SHELF, A), (HOLD, A), (HOLDS, A), (STORE, A), (DISK, A)];
    assert_eq!(subs[0].0, expected(&shelf));
    assert_eq!(subs[1].0, expected(&[(DISK, A), (OAK, A), (OPENS, C)]));
    assert_eq!(main, []);
}

#[test]
fn a_node_the_spec_diff_removes_is_in_a_part_as_its_removal() {
    let change = report(&[(HOLD, C), (FITS, R), (OPENS, R)], &[]);
    let (subs, main) = parted(&change, &[(1, &[HOLD]), (2, &[OPENS])], &[], &[]);
    assert_eq!(subs[0].0, expected(&[(HOLD, C), (FITS, R)]));
    assert_eq!(subs[1].0, expected(&[(OPENS, R)]));
    assert_eq!(main, []);
}

#[test]
fn a_node_of_the_spec_diff_in_no_sub_assembly_s_part_is_in_the_main_s_own_part() {
    let change = report(&[(OAK, A), (HOLDS, C), (OPENS, C), (STORE, C)], &[]);
    let named: [(u32, &[&str]); 3] = [(1, &[HOLDS]), (2, &[OPENS]), (3, &[OAK])];
    let (subs, main) = parted(&change, &named, &[], &[]);
    assert_eq!(subs[0].0, expected(&[(HOLDS, C)]));
    assert_eq!(subs[1].0, expected(&[(OPENS, C)]));
    assert_eq!(main, expected(&[(OAK, A), (STORE, C)]));
}

#[test]
fn the_part_of_a_dropped_sub_assembly_is_in_the_main_s_own_part_but_for_what_the_base_holds() {
    let change = report(&[(HOLDS, C), (OPEN, C), (OPENS, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[HOLDS]), (2, &[OPEN])];
    let (subs, main) = parted(&change, &named, &[2], &[OPENS]);
    assert_eq!(subs[1], (expected(&[(OPEN, C), (OPENS, C)]), true));
    assert_eq!(main, expected(&[(OPEN, C)]));
    assert_eq!(parted(&change, &named, &[2], &[]).1, subs[1].0);
    let (subs, main) = parted(&change, &named, &[], &[OPENS]);
    assert!(!subs[1].1);
    assert_eq!(main, []);
}

/// [`whole`]'s intent, split into the shelf, which meets its first aim, and the door, which meets
/// its second.
pub(super) fn split_intent() -> Value {
    let sub = |name: &str, aim: u32| json!({"name": name, "aims": [aim], "size": "M", "hiddenBy": "A flag keeps it off."});
    let mut intent = whole();
    intent["split"] = json!([sub("The shelf", 1), sub("The door", 2)]);
    intent
}

/// A main Assembly at Specify, whose intent, split in two, the person agreed.
pub(super) fn main_at_specify() -> YardLog {
    let mut log = started();
    send(&mut log, &json!([split_intent()]), 1);
    decide(&mut log, "intent", Verdict::Approved, 2, &facts());
    move_to(&mut log, "order", "specify", 3);
    log
}

/// The approval `id` of the spec diff, which answers each point as `named` gives, and the third,
/// what the intent keeps, with a reason where `named` leaves it out.
fn answering(id: &str, named: &[(u32, &[&str])]) -> Value {
    let mut answers: Vec<Value> = (named.iter())
        .map(|(to, keys)| json!({"to": to, "metBy": keys}))
        .collect();
    if !named.iter().any(|(to, _)| *to == 3) {
        answers.push(json!({"to": 3, "because": "Nothing states the floor."}));
    }
    json!({"id": id, "kind": "approval", "stage": "specify", "title": "Spec",
           "gate": "spec-approved", "answers": answers})
}

/// Writes `batch` to `log` at `seconds`, sending it where `send` says, each of its `loft` blocks
/// recording `report`; refused, the faults, Yard Log left as it was.
pub(super) fn viewed(
    log: &mut YardLog,
    batch: &Value,
    report: &Datum,
    (seconds, send): (u64, bool),
) -> Result<(), Vec<(String, String)>> {
    let inputs = crate::common::inputs(batch);
    let reports = (inputs.iter())
        .map(|input| (input.id.clone(), Ok((recorded().0, report.clone()))))
        .collect();
    let context = yardlog::write::Context {
        send,
        ..context(&main_agent(), seconds)
    };
    let before = log.clone();
    match yardlog::write::write_with(log, &inputs, &context, &reports, &facts()) {
        Ok(_) => Ok(()),
        Err(refusal) => {
            assert_eq!(*log, before, "a refused batch changed Yard Log");
            Err(faults(&refusal))
        }
    }
}

/// Records the view `view` of `report` at Specify and sends after it the approval `id`, which
/// answers the points as `named` gives, at `seconds`.
pub(super) fn send_spec(
    log: &mut YardLog,
    (view, id): (&str, &str),
    report: &Datum,
    named: &[(u32, &[&str])],
    seconds: u64,
) -> Result<(), Vec<(String, String)>> {
    let view = json!({"id": view, "kind": "loft", "stage": "specify", "view": "spec-change"});
    viewed(
        log,
        &json!([view, answering(id, named)]),
        report,
        (seconds, true),
    )
}

/// [`main_at_specify`], whose spec diff `report`, answered as `named` gives, the person approved,
/// at Build.
pub(super) fn main_at_build(report: &Datum, named: &[(u32, &[&str])]) -> YardLog {
    let mut log = main_at_specify();
    send_spec(&mut log, ("view", "spec"), report, named, 4).unwrap();
    decide(&mut log, "spec", Verdict::Approved, 5, &facts());
    move_to(&mut log, "specify", "build", 6);
    log
}

/// The task `id` of Build that serves `serves`, open, and that the sub-assembly `number` works
/// where one is given.
pub(super) fn worked(id: &str, number: Option<u32>, serves: &[&str]) -> Value {
    let mut task = json!({"id": id, "kind": "task", "stage": "build", "title": id,
                          "state": "open", "serves": serves});
    if let Some(number) = number {
        task["subAssembly"] = json!(number);
    }
    task
}

/// The plan of Build, with `tasks`.
pub(super) fn plan(tasks: &[Value]) -> Value {
    let mut batch = vec![gated("plan", "build", "plan-approved", "Build it.")];
    batch.extend_from_slice(tasks);
    Value::Array(batch)
}

/// The nodes of each part of the main Assembly `log`'s approved spec diff, and of the main's own.
fn approved(log: &YardLog) -> Option<Parted> {
    let parts = parts::approved(log, &BTreeSet::new())?;
    let subs = (parts.subs.iter())
        .map(|part| (listed(&part.nodes), part.dropped))
        .collect();
    Some((subs, listed(&parts.main)))
}

#[test]
fn a_main_assembly_s_parts_are_those_of_the_spec_diff_the_person_approved() {
    let change = report(&[(HOLDS, C), (OPENS, C), (OAK, A)], &[]);
    let named: [(u32, &[&str]); 3] = [(1, &[SHELF]), (2, &[DOOR]), (3, &[OAK])];
    let mut log = main_at_specify();
    send_spec(&mut log, ("view", "spec"), &change, &named, 4).unwrap();
    assert_eq!(approved(&log), None, "no spec diff is approved yet");
    decide(&mut log, "spec", Verdict::Approved, 5, &facts());
    let (subs, main) = approved(&log).unwrap();
    assert_eq!(
        subs,
        [
            (expected(&[(HOLDS, C)]), false),
            (expected(&[(OPENS, C)]), false)
        ]
    );
    assert_eq!(main, expected(&[(OAK, A)]));
    let part = &parts::approved(&log, &BTreeSet::new()).unwrap().subs[1];
    assert_eq!((part.number, part.name), (2, Some("The door")));
    let mut unsplit = started();
    crate::assembly::pass(&mut unsplit, "order", "intent-agreed", 1);
    move_to(&mut unsplit, "order", "specify", 3);
    crate::assembly::pass(&mut unsplit, "specify", "spec-approved", 4);
    assert_eq!(
        unsplit.assembly().unwrap().pins.len(),
        1,
        "its spec diff is pinned"
    );
    assert_eq!(approved(&unsplit), None, "an Assembly that is not split");
}

#[test]
fn a_sub_assembly_whose_task_the_main_drops_gives_its_part_to_the_main() {
    let change = report(&[(HOLDS, C), (OPENS, C)], &[]);
    let mut log = main_at_build(&change, &[(1, &[HOLDS]), (2, &[OPENS])]);
    let tasks = [
        worked("shelf", Some(1), &[HOLDS]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let dropping = json!([{"id": "door", "kind": "task", "stage": "build", "title": "door",
                           "state": "dropped", "reason": "The door waits."}]);
    crate::assembly::write(&mut log, &dropping, &context(&main_agent(), 9));
    let (subs, main) = approved(&log).unwrap();
    assert_eq!(subs[1], (expected(&[(OPENS, C)]), true));
    assert_eq!(main, expected(&[(OPENS, C)]));
    let settled = BTreeSet::from([key(OPENS)]);
    assert_eq!(parts::approved(&log, &settled).unwrap().main, []);
}

#[test]
fn a_spec_diff_that_leaves_a_sub_assembly_no_criterion_it_adds_or_changes_is_refused_naming_it() {
    let change = report(&[(HOLDS, C), (OPEN, C)], &[]);
    let mut log = main_at_specify();
    let found = send_spec(
        &mut log,
        ("view", "spec"),
        &change,
        &[(1, &[HOLDS]), (2, &[OPEN])],
        4,
    )
    .unwrap_err();
    assert_eq!(found.len(), 1, "{found:?}");
    let (field, message) = &found[0];
    assert_eq!(field, "answers");
    for words in [
        "the sub-assembly 2 (\"The door\") holds in its part no criterion",
        "a sub-assembly delivers a part its own tests can measure",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
}

#[test]
fn a_criterion_is_in_a_part_where_the_answer_names_it_or_a_node_above_it() {
    let change = report(&[(HOLDS, C), (OPENS, C)], &[]);
    for door in [OPENS, OPEN, DOOR] {
        let mut log = main_at_specify();
        let named: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[door])];
        let sent = send_spec(&mut log, ("view", "spec"), &change, &named, 4);
        assert_eq!(sent, Ok(()), "{door}");
    }
}

#[test]
fn a_part_whose_only_criteria_the_spec_diff_removes_is_refused() {
    let change = report(&[(HOLDS, C), (OPEN, C), (OPENS, R)], &[]);
    let mut log = main_at_specify();
    let named: [(u32, &[&str]); 2] = [(1, &[HOLDS]), (2, &[OPEN])];
    let found = send_spec(&mut log, ("view", "spec"), &change, &named, 4).unwrap_err();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("the sub-assembly 2"), "{found:?}");
}

#[test]
fn a_sub_assembly_whose_task_the_main_dropped_is_not_named_when_the_spec_diff_is_sent_again() {
    let change = report(&[(HOLDS, C), (OPENS, C)], &[]);
    let mut log = main_at_build(&change, &[(1, &[HOLDS]), (2, &[OPENS])]);
    let tasks = [
        worked("shelf", Some(1), &[HOLDS]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let dropping = json!([{"id": "door", "kind": "task", "stage": "build", "title": "door",
                           "state": "dropped", "reason": "The door waits."}]);
    crate::assembly::write(&mut log, &dropping, &context(&main_agent(), 9));
    let asked = Back {
        to: "specify".to_owned(),
        reason: "The door changes.".to_owned(),
        at: at(10),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: yardlog::actor::act::Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(&mut log, &asked, &facts()).unwrap();
    // Neither the shelf's part nor the door's holds a criterion; only the shelf is named.
    let unmeasured = report(&[(HOLD, C), (OPEN, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[HOLD]), (2, &[OPEN])];
    let found = send_spec(
        &mut log.clone(),
        ("again", "spec-2"),
        &unmeasured,
        &named,
        11,
    );
    let found = found.unwrap_err();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.contains("the sub-assembly 1"), "{found:?}");
    let again = report(&[(HOLDS, C), (OPEN, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[HOLDS]), (2, &[OPEN])];
    assert_eq!(
        send_spec(&mut log, ("again", "spec-2"), &again, &named, 11),
        Ok(())
    );
}

//! The measure of an Assembly's spec diff: the smallest size whose bounds hold the Features,
//! Requirements and criteria it adds, changes or removes, each node counted once by its own kind
//! and nodes of any other kind not at all; and, for a main Assembly, the measure of each part of
//! it, each sub-assembly's and the main's own, taken from the answer as sent. A sub-assembly's
//! own spec diff, and a dropped sub-assembly's part, is given none.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use yardlog::assembly::answered::Touch;
use yardlog::assembly::sizing::measure::{self, Measure, PartMeasure, Whose};
use yardlog::assembly::{gates, parts};
use yardlog::record::answer::{Answer, Met};
use yardlog::record::body::Verdict;
use yardlog::record::datum::Datum;
use yardlog::record::intent::Size;
use yardlog::{Key, YardLog};

use crate::assembly::documents::parts::{
    DOOR, FITS, HOLD, HOLDS, OAK, OPEN, OPENS, SHELF, main_at_build, main_at_specify, plan, report,
    worked,
};
use crate::assembly::documents::sub_assembly_start::{main_planned, recorded_sub};
use crate::assembly::{decide, facts, pass, send, started, write};
use crate::common::{context, main_agent};

const A: Touch = Touch::Added;
const C: Touch = Touch::Changed;
const R: Touch = Touch::Removed;

const S: Size = Size::Small;
const M: Size = Size::Medium;
const L: Size = Size::Large;
const XL: Size = Size::ExtraLarge;

/// The measure of the size `size` and the Features, Requirements and criteria `figures` gives, in
/// that order.
const fn measured(size: Size, figures: [u32; 3]) -> Measure {
    let [features, requirements, criteria] = figures;
    Measure {
        size,
        features,
        requirements,
        criteria,
    }
}

/// The key of the node numbered `at`, past those of the parts' nodes.
pub(super) fn numbered(at: usize) -> String {
    format!("01a1646f-0000-7000-8000-{:012x}", 0x1000 + at)
}

/// The report of a `spec-change` view whose change touches, for each entry, as many nodes of its
/// kind as it says, each a node of its own, as the entry says.
pub(super) fn spec_diff(touched: &[(&str, u32, Touch)]) -> Datum {
    let mut lists: [Vec<Value>; 3] = Default::default();
    let each =
        (touched.iter()).flat_map(|(kind, count, touch)| (0..*count).map(move |_| (*kind, *touch)));
    for (at, (kind, touch)) in each.enumerate() {
        let list = match touch {
            Touch::Added => &mut lists[0],
            Touch::Changed => &mut lists[1],
            Touch::Removed => &mut lists[2],
        };
        list.push(
            json!({"key": numbered(at), "kind": kind, "name": format!("{kind} {at}"),
                         "label": null}),
        );
    }
    let [added, changed, removed] = lists;
    Datum::from(
        &json!({"status": {"base": {"added": added, "changed": changed,
                                            "removed": removed}}}),
    )
}

/// The measure of the whole spec diff `report` of the Assembly whose Yard Log is `log`, which no
/// approval follows yet.
fn whole(log: &YardLog, report: &Datum) -> Measure {
    measure::of(log, report, None).unwrap().whole
}

/// The answer that names, for each point, the nodes given with it.
pub(super) fn answer(named: &[(u32, &[&str])]) -> Answer {
    let met = |(to, keys): &(u32, &[&str])| Met {
        to: *to,
        met_by: keys.iter().map(|text| Key::parse(text).unwrap()).collect(),
        because: None,
    };
    Answer {
        answers: named.iter().map(met).collect(),
        open: Vec::new(),
    }
}

/// Each part of the spec diff `report` of the main Assembly whose Yard Log is `log`, as `named`
/// answers its intent, with its measure.
fn parted<'a>(
    log: &'a YardLog,
    report: &'a Datum,
    named: &[(u32, &[&str])],
) -> Vec<PartMeasure<'a>> {
    let parts = measure::of(log, report, Some(&answer(named)))
        .unwrap()
        .parts;
    parts.expect("a main Assembly's spec diff that an answer follows has parts")
}

/// The part of the sub-assembly `number` of the split into the shelf and the door, each of which
/// the split gives the size M, with its measure; none for a dropped one.
const fn sub(number: u32, measure: Option<Measure>) -> PartMeasure<'static> {
    let name = if number == 1 { "The shelf" } else { "The door" };
    PartMeasure {
        whose: Whose::Sub {
            number,
            name: Some(name),
            planned: Some(M),
        },
        measure,
    }
}

/// The main's own part, with its measure.
const fn main_s(measure: Measure) -> PartMeasure<'static> {
    PartMeasure {
        whose: Whose::Main,
        measure: Some(measure),
    }
}

#[test]
fn a_spec_diff_measures_the_smallest_size_whose_bounds_hold_its_features_requirements_and_criteria()
{
    let log = started();
    let cases = [
        ([0, 0, 0], S),
        ([1, 4, 18], S),
        ([2, 4, 18], M),
        ([1, 5, 18], M),
        ([1, 4, 19], M),
        ([3, 12, 54], M),
        ([4, 12, 54], L),
        ([3, 13, 54], L),
        ([3, 12, 55], L),
        ([6, 30, 135], L),
        ([7, 30, 135], XL),
        ([6, 31, 135], XL),
        ([6, 30, 136], XL),
    ];
    for (figures, size) in cases {
        let [features, requirements, criteria] = figures;
        let change = spec_diff(&[
            ("feature", features, C),
            ("requirement", requirements, C),
            ("criterion", criteria, C),
        ]);
        assert_eq!(whole(&log, &change), measured(size, figures), "{figures:?}");
    }
}

#[test]
fn each_node_the_spec_diff_adds_changes_or_removes_counts_once_whatever_the_change() {
    let log = started();
    for touch in [A, C, R] {
        let change = spec_diff(&[
            ("feature", 2, touch),
            ("requirement", 5, touch),
            ("criterion", 19, touch),
        ]);
        assert_eq!(whole(&log, &change), measured(M, [2, 5, 19]), "{touch:?}");
    }
    let mixed = spec_diff(&[
        ("criterion", 6, A),
        ("criterion", 6, C),
        ("criterion", 7, R),
    ]);
    assert_eq!(whole(&log, &mixed), measured(M, [0, 0, 19]));
    let entry = json!({"key": HOLDS, "kind": "criterion", "name": "It holds them all.",
                       "label": null});
    let twice = Datum::from(
        &json!({"status": {"base": {"added": [], "changed": [entry, entry],
                                                        "removed": [entry]}}}),
    );
    assert_eq!(whole(&log, &twice), measured(S, [0, 0, 1]));
}

#[test]
fn each_requirement_and_criterion_of_a_feature_the_spec_diff_adds_or_removes_counts_by_its_kind() {
    let log = started();
    let added = report(&[(SHELF, A), (HOLD, A), (HOLDS, A), (FITS, A)], &[]);
    assert_eq!(whole(&log, &added), measured(S, [1, 1, 2]));
    let removed = report(&[(DOOR, R), (OPEN, R), (OPENS, R)], &[]);
    assert_eq!(whole(&log, &removed), measured(S, [1, 1, 1]));
    // A Feature the spec diff changes counts alone where its Requirements and criteria stay.
    let changed = report(&[(SHELF, C)], &[]);
    assert_eq!(whole(&log, &changed), measured(S, [1, 0, 0]));
}

#[test]
fn decisions_components_constraints_quality_attributes_and_other_kinds_count_toward_no_figure() {
    let log = started();
    let others = [
        ("decision", 40, A),
        ("component", 40, C),
        ("constraint", 40, A),
        ("quality_attribute", 40, R),
        ("section", 40, A),
        ("feature_group", 10, C),
        ("product", 1, C),
        ("interface", 5, A),
    ];
    assert_eq!(whole(&log, &spec_diff(&others)), measured(S, [0, 0, 0]));
    let mut with_one = others.to_vec();
    with_one.push(("criterion", 1, A));
    assert_eq!(whole(&log, &spec_diff(&with_one)), measured(S, [0, 0, 1]));
}

#[test]
fn a_sub_assembly_s_spec_diff_is_given_no_measure() {
    let mut main = main_planned();
    let sub = recorded_sub(&mut main);
    let change = report(&[(HOLD, C), (HOLDS, C)], &[]);
    let named = answer(&[(1, &[SHELF])]);
    assert_eq!(measure::of(&sub, &change, None), None);
    assert_eq!(measure::of(&sub, &change, Some(&named)), None);
    assert!(measure::of(&main, &change, Some(&named)).is_some());
}

#[test]
fn a_main_assembly_s_spec_diff_measures_each_sub_assembly_s_part_and_the_main_s_own_last() {
    let log = main_at_specify();
    let change = report(
        &[(HOLDS, C), (FITS, C), (OPEN, C), (OPENS, C), (OAK, A)],
        &[],
    );
    let named: [(u32, &[&str]); 3] = [(1, &[HOLDS]), (2, &[DOOR]), (3, &[OAK])];
    let found = measure::of(&log, &change, Some(&answer(&named))).unwrap();
    assert_eq!(found.whole, measured(S, [0, 1, 3]));
    assert_eq!(found.intent, Some(L), "the size the agreed intent holds");
    assert_eq!(
        found.parts.unwrap(),
        [
            sub(1, Some(measured(S, [0, 0, 1]))),
            sub(2, Some(measured(S, [0, 1, 1]))),
            main_s(measured(S, [0, 0, 1])),
        ]
    );
    assert_eq!(measure::of(&log, &change, None).unwrap().parts, None);
    let mut unsplit = started();
    pass(&mut unsplit, "order", "intent-agreed", 1);
    let alone = measure::of(&unsplit, &change, Some(&answer(&named))).unwrap();
    assert_eq!((alone.parts, alone.intent), (None, Some(L)));
}

#[test]
fn each_part_is_taken_from_the_answer_as_sent_by_the_rule_that_gives_a_sub_assembly_its_part() {
    let log = main_at_specify();
    let change = report(
        &[(SHELF, A), (HOLD, A), (HOLDS, A), (FITS, A), (OPENS, C)],
        &[],
    );
    // A new criterion's new Requirement and Feature come into its part with it.
    let named: [(u32, &[&str]); 2] = [(1, &[HOLDS]), (2, &[OPENS])];
    let found = parted(&log, &change, &named);
    assert_eq!(
        found,
        [
            sub(1, Some(measured(S, [1, 1, 1]))),
            sub(2, Some(measured(S, [0, 0, 1]))),
            main_s(measured(S, [0, 0, 1])),
        ]
    );
    let split = &gates::agreed(&log).unwrap().split;
    let (dropped, settled) = (BTreeSet::new(), BTreeSet::new());
    let given = parts::of(&change, &answer(&named), split, &dropped, &settled);
    let by_rule: Vec<Option<Measure>> = (given.subs.iter().map(|part| &part.nodes[..]))
        .chain([&given.main[..]])
        .map(|nodes| Some(Measure::of(nodes)))
        .collect();
    let measures: Vec<Option<Measure>> = found.iter().map(|part| part.measure).collect();
    assert_eq!(measures, by_rule);
    let whole_shelf: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[OPENS])];
    assert_eq!(
        parted(&log, &change, &whole_shelf)[0],
        sub(1, Some(measured(S, [1, 1, 2])))
    );
}

#[test]
fn a_node_of_a_part_that_the_spec_diff_leaves_as_it_is_counts_toward_no_figure() {
    let log = main_at_specify();
    let change = report(&[(HOLDS, C), (OPENS, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[SHELF]), (2, &[DOOR])];
    assert_eq!(
        parted(&log, &change, &named),
        [
            sub(1, Some(measured(S, [0, 0, 1]))),
            sub(2, Some(measured(S, [0, 0, 1]))),
            main_s(measured(S, [0, 0, 0])),
        ]
    );
}

#[test]
fn a_node_in_the_parts_of_two_sub_assemblies_counts_in_the_measure_of_each() {
    let log = main_at_specify();
    let change = report(&[(HOLD, C), (HOLDS, C), (OPENS, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[HOLD]), (2, &[HOLD, OPENS])];
    assert_eq!(
        parted(&log, &change, &named),
        [
            sub(1, Some(measured(S, [0, 1, 1]))),
            sub(2, Some(measured(S, [0, 1, 2]))),
            main_s(measured(S, [0, 0, 0])),
        ]
    );
    assert_eq!(whole(&log, &change), measured(S, [0, 1, 2]));
}

#[test]
fn a_dropped_sub_assembly_is_given_no_measure_and_its_part_is_measured_as_the_main_s() {
    let change = report(&[(HOLDS, C), (OPENS, C)], &[]);
    let named: [(u32, &[&str]); 2] = [(1, &[HOLDS]), (2, &[OPENS])];
    let mut log = main_at_build(&change, &named);
    let tasks = [
        worked("shelf", Some(1), &[HOLDS]),
        worked("door", Some(2), &[OPENS]),
    ];
    send(&mut log, &plan(&tasks), 7);
    decide(&mut log, "plan", Verdict::Approved, 8, &facts());
    let dropping = json!([{"id": "door", "kind": "task", "stage": "build", "title": "door",
                           "state": "dropped", "reason": "The door waits."}]);
    write(&mut log, &dropping, &context(&main_agent(), 9));
    assert_eq!(
        parted(&log, &change, &named),
        [
            sub(1, Some(measured(S, [0, 0, 1]))),
            sub(2, None),
            main_s(measured(S, [0, 0, 1])),
        ]
    );
}

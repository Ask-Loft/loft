//! The merge of a record whose kind or variant differs between the sides (F-32): what the result
//! holds always reads, whatever each side made of the record, and a conflict names a difference.
//! The record is one of a decision's, an Option, a Driver or a Consequence, all under one key.

use std::fmt::Write as _;
use std::sync::LazyLock;

use loftspec::change::merge::MergedTree;
use loftspec::codec::Files;
use loftspec::codec::schema::{Kind, field};
use loftspec::paths::SpecPath;

use crate::common::generate::edit_tree::{Top, Y};
use crate::common::generate::merge_keys::flatten;
use crate::common::merge::tree::{file, merged_files, read};
use crate::common::merge::{
    CRITERIA, feature, merged, merged_at, read_back, requirement, shall, three_requirements, with,
};
use crate::common::text::{FEATURE, files, indented, replaced, text};

const CHOICE: &str = "decisions/choice.yaml";

const DECISION: &str = "00000000-0000-7000-8000-000000000070";

/// The key of the one record each version of the decision holds.
const KEY: &str = "00000000-0000-7000-8000-000000000071";

/// Nodes of the small document that a record names as its subject.
const REQUIREMENT: &str = "00000000-0000-7000-8000-000000000004";
const FEATURE_KEY: &str = "00000000-0000-7000-8000-000000000003";

/// The Requirement that the base of a tree holds and both sides delete.
const DELETED: &str = "00000000-0000-7000-8000-0000000000c2";

/// The decision holding `record`, a list of one record.
fn choice(record: &str) -> String {
    format!(
        "key: {DECISION}
slug: choice
title: \"Choice\"
context: \"Context.\"
state:
  kind: proposed
{record}"
    )
}

fn option(title: &str) -> String {
    choice(&format!(
        "options:\n  - key: {KEY}\n    title: \"{title}\"\n    description: \"D.\"\n"
    ))
}

fn local(label: &str, statement: &str) -> String {
    choice(&format!(
        "drivers:\n  - key: {KEY}\n    kind: local\n    label: \"{label}\"\n    statement: \"{statement}\"\n"
    ))
}

fn about(subject: &str) -> String {
    choice(&format!(
        "drivers:\n  - key: {KEY}\n    kind: subject\n    subject: {subject}\n"
    ))
}

fn consequence(kind: &str, statement: &str, subject: Option<&str>) -> String {
    let subject = subject.map_or_else(String::new, |key| format!("    subject: {key}\n"));
    choice(&format!(
        "consequences:\n  - key: {KEY}\n    kind: {kind}\n    statement: \"{statement}\"\n{subject}"
    ))
}

/// A field in conflict, and the value of each side that gives it one, by the side's name.
type Conflict<'a> = (&'a str, &'a [(&'a str, &'a str)]);

/// `version` with `conflicts` on its record.
fn conflicted(version: &str, conflicts: &[Conflict<'_>]) -> String {
    let mut text = format!("{version}    conflicts:\n");
    for (field, sides) in conflicts {
        writeln!(text, "      - field: {field}").unwrap();
        for (side, value) in *sides {
            writeln!(text, "        {side}: {value}").unwrap();
        }
    }
    text
}

/// Merges the decision's three versions, which must give `expected` and read in a tree.
#[track_caller]
fn gives(base: &str, ours: &str, theirs: &str, expected: &str) {
    let (text, count) = merged_at(CHOICE, base, ours, theirs);
    assert_eq!(text, expected);
    assert_eq!(count, expected.matches("- field: ").count());
    read_back(CHOICE, &text);
}

#[test]
fn a_required_field_the_sides_give_apart_and_base_lacks_holds_ours_with_a_conflict() {
    let base = about(REQUIREMENT);
    let turned = consequence("risk", "S.", None);
    let kept = local("L", "T.");
    let conflict = |held, ours, theirs| {
        conflicted(
            &consequence("risk", held, None),
            &[("statement", &[("ours", ours), ("theirs", theirs)])],
        )
    };
    gives(&base, &turned, &kept, &conflict("S.", "\"S.\"", "\"T.\""));
    gives(&base, &kept, &turned, &conflict("T.", "\"T.\"", "\"S.\""));
}

#[test]
fn a_required_field_that_both_sides_give_a_record_they_turn_into_one_kind_holds_ours() {
    let [benefit, risk] = ["benefit", "risk"].map(|kind| consequence(kind, "S.", None));
    let [one, two] = ["One", "Two"].map(option);
    for (base, first, second, field, values) in [
        (&one, &benefit, &risk, "kind", ["benefit", "risk"]),
        (&risk, &one, &two, "title", ["\"One\"", "\"Two\""]),
    ] {
        let expected = |held: &str, [ours, theirs]: [&str; 2]| {
            conflicted(held, &[(field, &[("ours", ours), ("theirs", theirs)])])
        };
        let [left, right] = values;
        gives(base, first, second, &expected(first, [left, right]));
        gives(base, second, first, &expected(second, [right, left]));
    }
}

#[test]
fn a_required_field_that_a_change_of_kind_leaves_out_keeps_its_base_value_with_a_conflict() {
    let base = consequence("cost", "S.", None);
    let option = option("O");
    let driver = about(FEATURE_KEY);
    // The Consequence takes the subject that the Driver gives it, as one side's change.
    let kept = consequence("cost", "S.", Some(FEATURE_KEY));
    let conflict = |side, [ours, theirs]: [&str; 2]| {
        let kinds = [("base", "consequence"), ("ours", ours), ("theirs", theirs)];
        let statement = [("base", "\"S.\""), (side, "\"S.\"")];
        conflicted(&kept, &[("statement", &statement), ("recordKind", &kinds)])
    };
    let [as_ours, as_theirs] = [["option", "driver"], ["driver", "option"]];
    gives(&base, &option, &driver, &conflict("ours", as_ours));
    gives(&base, &driver, &option, &conflict("theirs", as_theirs));
}

#[test]
fn a_record_both_sides_turn_into_one_variant_conflicts_only_over_the_field_they_give_apart() {
    let time = local("Time", "S.");
    let cost = local("Cost", "S.");
    let carried: Conflict<'_> = ("statement", &[("ours", "\"Prior.\"")]);
    for (ours, theirs, sides) in [
        (&time, &cost, [("ours", "\"Time\""), ("theirs", "\"Cost\"")]),
        (&cost, &time, [("ours", "\"Cost\""), ("theirs", "\"Time\"")]),
    ] {
        let label: Conflict<'_> = ("label", &sides);
        gives(&option("O"), ours, theirs, &conflicted(ours, &[label]));
        // A conflict an input already holds stays, before the one the merge finds.
        let holding = conflicted(ours, &[carried]);
        let expected = conflicted(ours, &[carried, label]);
        gives(&option("O"), &holding, theirs, &expected);
    }
}

#[test]
fn a_record_the_sides_turn_into_two_variants_holds_one_whole_and_conflicts_over_each_field() {
    let base = consequence("cost", "S.", Some(REQUIREMENT));
    let local = local("Cost", "T.");
    let about = about(REQUIREMENT);
    let subject = [("base", REQUIREMENT), ("theirs", REQUIREMENT)];
    let as_local: [Conflict<'_>; 4] = [
        ("kind", &[("ours", "local"), ("theirs", "subject")]),
        ("label", &[("ours", "\"Cost\"")]),
        ("statement", &[("base", "\"S.\""), ("ours", "\"T.\"")]),
        ("subject", &subject),
    ];
    gives(&base, &local, &about, &conflicted(&local, &as_local));
    let as_about: [Conflict<'_>; 4] = [
        ("kind", &[("ours", "subject"), ("theirs", "local")]),
        ("label", &[("theirs", "\"Cost\"")]),
        ("statement", &[("base", "\"S.\""), ("theirs", "\"T.\"")]),
        ("subject", &[("base", REQUIREMENT), ("ours", REQUIREMENT)]),
    ];
    gives(&base, &about, &local, &conflicted(&about, &as_about));
}

#[test]
fn a_driver_both_sides_add_in_two_variants_conflicts_only_over_the_fields_that_differ() {
    let local = local("Time", "S.");
    let about = about(FEATURE_KEY);
    for (ours, theirs, kinds, [local_side, about_side]) in [
        (&local, &about, ["local", "subject"], ["ours", "theirs"]),
        (&about, &local, ["subject", "local"], ["theirs", "ours"]),
    ] {
        let conflicts: [Conflict<'_>; 4] = [
            ("kind", &[("ours", kinds[0]), ("theirs", kinds[1])]),
            ("label", &[(local_side, "\"Time\"")]),
            ("statement", &[(local_side, "\"S.\"")]),
            ("subject", &[(about_side, FEATURE_KEY)]),
        ];
        gives("", ours, theirs, &conflicted(ours, &conflicts));
    }
}

#[test]
fn a_requirement_both_sides_add_in_two_forms_conflicts_only_over_the_slots_that_differ() {
    let base = feature();
    let add = |form: &str, slot: &str| {
        let added = with(
            &requirement("d1"),
            &[(
                "form: ubiquitous\n",
                &format!("form: {form}\n      {slot}: \"a key exists\"\n"),
            )],
        );
        with(
            &base,
            &[(
                "qualityAttributes:\n",
                &format!("{added}qualityAttributes:\n"),
            )],
        )
    };
    let state = add("state_driven", "while");
    let event = add("event_driven", "when");
    for (ours, theirs, forms, [state_side, event_side]) in [
        (
            &state,
            &event,
            ["state_driven", "event_driven"],
            ["ours", "theirs"],
        ),
        (
            &event,
            &state,
            ["event_driven", "state_driven"],
            ["theirs", "ours"],
        ),
    ] {
        let (text, count) = merged(&base, ours, theirs);
        let last = shall("d1");
        let conflicts: [Conflict<'_>; 3] = [
            (
                "statement.form",
                &[("ours", forms[0]), ("theirs", forms[1])],
            ),
            ("statement.when", &[(event_side, "\"a key exists\"")]),
            ("statement.while", &[(state_side, "\"a key exists\"")]),
        ];
        let expected = with(ours, &[(&last, &conflicted(&last, &conflicts))]);
        assert_eq!(text, expected);
        assert_eq!(count, 3);
        read_back(FEATURE, &text);
    }
}

/// The small document's tree as each side has it, and as base does, with the Requirement that
/// both sides delete.
static TREES: LazyLock<[Files; 2]> = LazyLock::new(|| {
    let base = three_requirements();
    let side = with(&base, &[(&requirement("c2"), "")]);
    [side, base].map(|feature| {
        let mut files = files();
        files.insert(SpecPath::new(FEATURE), feature.into_bytes());
        files
    })
});

/// The tree of a side, or of base, with the decision `choice`.
fn tree(choice: &str, base: bool) -> Files {
    let mut files = TREES[usize::from(base)].clone();
    files.insert(SpecPath::new(CHOICE), choice.as_bytes().to_vec());
    files
}

/// Merges the trees of the three versions, both sides of which lack the Requirement keyed c2.
fn trees_merged(base: &str, ours: &str, theirs: &str) -> MergedTree {
    merged_files(&tree(base, true), &tree(ours, false), &tree(theirs, false))
}

#[test]
fn a_driver_turned_into_two_other_kinds_whose_subject_both_sides_deleted_is_ours_with_conflicts() {
    let base = about(DELETED);
    let option = option("O");
    let consequence = consequence("risk", "R.", None);
    let as_option = conflicted(
        &option,
        &[
            ("title", &[("ours", "\"O\"")]),
            ("description", &[("ours", "\"D.\"")]),
            ("recordKind", &kinds("option", "consequence")),
        ],
    );
    let as_consequence = conflicted(
        &consequence,
        &[
            ("kind", &[("ours", "risk")]),
            ("statement", &[("ours", "\"R.\"")]),
            ("recordKind", &kinds("consequence", "option")),
        ],
    );
    for (ours, theirs, expected) in [
        (&option, &consequence, as_option),
        (&consequence, &option, as_consequence),
    ] {
        let merged = trees_merged(&base, ours, theirs);
        assert_eq!(file(&merged, CHOICE), expected);
        assert_eq!(read(&merged), merged.document);
        assert_eq!(merged.conflicts, 3);
    }
}

/// The sides of a conflict over the kind of a record that base holds as a Driver.
fn kinds<'a>(ours: &'a str, theirs: &'a str) -> [(&'a str, &'a str); 3] {
    [("base", "driver"), ("ours", ours), ("theirs", theirs)]
}

#[test]
fn a_driver_turned_into_two_other_kinds_takes_the_subject_a_side_gives_for_one_both_deleted() {
    let base = about(DELETED);
    let option = option("O");
    let consequence = consequence("risk", "R.", Some(FEATURE_KEY));
    let named = [("option", &option), ("consequence", &consequence)];
    for ([ours, theirs], turned, [left, right]) in [
        (named, "theirs", [DELETED, FEATURE_KEY]),
        ([named[1], named[0]], "ours", [FEATURE_KEY, DELETED]),
    ] {
        let merged = trees_merged(&base, ours.1, theirs.1);
        // A Driver about a subject holds no statement, which the Consequence gives it.
        let conflicts: [Conflict<'_>; 3] = [
            ("statement", &[(turned, "\"R.\"")]),
            (
                "subject",
                &[("base", DELETED), ("ours", left), ("theirs", right)],
            ),
            ("recordKind", &kinds(ours.0, theirs.0)),
        ];
        let expected = conflicted(&about(FEATURE_KEY), &conflicts);
        assert_eq!(file(&merged, CHOICE), expected);
        read(&merged);
    }
}

#[test]
fn a_conflict_an_input_holds_stays_where_a_repair_gives_its_field_the_value_of_both_sides() {
    let base = about(DELETED);
    let prior: Conflict<'_> = ("statement", &[("ours", "\"S.\""), ("theirs", "\"S.\"")]);
    let label: Conflict<'_> = ("label", &[("ours", "\"Time\""), ("theirs", "\"Cost\"")]);
    let ours = local("Time", "S.");
    let holding = conflicted(&ours, &[prior]);
    let theirs = local("Cost", "S.");
    let merged = trees_merged(&base, &holding, &theirs);
    assert_eq!(file(&merged, CHOICE), conflicted(&ours, &[prior, label]));
    read(&merged);
    // One that base holds and a side removed is settled, though the other side still holds it.
    let merged = trees_merged(&conflicted(&base, &[prior]), &holding, &theirs);
    assert_eq!(file(&merged, CHOICE), conflicted(&ours, &[label]));
}

#[test]
fn a_driver_that_a_side_turns_into_a_node_elsewhere_is_ours_where_both_deleted_its_subject() {
    // No side's kind defines a subject, so none conflicts, and only base's names the deleted node.
    let base = tree(&about(DELETED), true);
    let held = option("O");
    let option = tree(&held, false);
    let added = format!("{CRITERIA}      - key: {KEY}\n        name: \"C.\"\n");
    let criterion = replaced(&tree(&choice(""), false), FEATURE, CRITERIA, &added);
    let as_option = conflicted(
        &held,
        &[
            ("title", &[("ours", "\"O\"")]),
            ("description", &[("ours", "\"D.\"")]),
            ("recordKind", &kinds("option", "criterion")),
            (
                "parent",
                &[
                    ("base", DECISION),
                    ("ours", DECISION),
                    ("theirs", REQUIREMENT),
                ],
            ),
        ],
    );
    let merged = merged_files(&base, &option, &criterion);
    assert_eq!(file(&merged, CHOICE), as_option);
    assert_eq!(file(&merged, FEATURE), text(&option, FEATURE));
    assert_eq!(merged.conflicts, 4);
    read(&merged);
    let on_criterion: [Conflict<'_>; 3] = [
        ("name", &[("ours", "\"C.\"")]),
        ("recordKind", &kinds("criterion", "option")),
        (
            "parent",
            &[
                ("base", DECISION),
                ("ours", REQUIREMENT),
                ("theirs", DECISION),
            ],
        ),
    ];
    let merged = merged_files(&base, &criterion, &option);
    let conflicts = indented(&conflicted("", &on_criterion), "    ");
    let expected = replaced(&criterion, FEATURE, &added, &format!("{added}{conflicts}"));
    assert_eq!(file(&merged, FEATURE), text(&expected, FEATURE));
    assert_eq!(file(&merged, CHOICE), choice(""));
    assert_eq!(merged.conflicts, 3);
    read(&merged);
}

/// Every version of the record that [`sweep`] merges: each kind and variant, with values
/// that two versions share and values they do not.
fn versions() -> Vec<String> {
    vec![
        option("O"),
        option("P"),
        consequence("cost", "S.", None),
        consequence("risk", "T.", None),
        consequence("cost", "S.", Some(REQUIREMENT)),
        local("Time", "S."),
        local("Cost", "S."),
        local("Cost", "T."),
        about(REQUIREMENT),
        about(FEATURE_KEY),
    ]
}

/// The fields of the merged record that conflict although both sides agree on the value it holds,
/// so that the person has nothing to choose.
fn idle(text: &str) -> Vec<String> {
    let version = flatten(Top::Record(Kind::Decision), text.as_bytes());
    let record = &version.keyed[KEY].own;
    let conflicts = record.get(field::CONFLICTS).map_or(&[][..], Y::items);
    conflicts
        .iter()
        .filter_map(|conflict| {
            let name = conflict.get(field::FIELD)?.text()?;
            let [ours, theirs] = [field::OURS, field::THEIRS].map(|side| conflict.get(side));
            (ours == theirs && ours == record.get(name)).then(|| name.to_owned())
        })
        .collect()
}

/// The list that holds the decision's one record, which names the record's kind.
fn list(text: &str) -> Option<&'static str> {
    ["\noptions:", "\ndrivers:", "\nconsequences:"]
        .into_iter()
        .find(|list| text.contains(list))
}

/// Whether `merged` holds a conflict over the record's kind exactly where it lacks a side's change
/// of that kind.
fn tells_kind(base: &str, sides: [&String; 2], merged: &str) -> bool {
    let lost = |side: &String| list(side) != list(base) && list(side) != list(merged);
    merged.contains("- field: recordKind\n") == sides.into_iter().any(lost)
}

/// Asserts that every pair of versions merges over each of `bases`, with as many conflicts in
/// either direction and none that is idle, and with one over the record's kind where the result
/// lacks a side's change of it. `merge` refuses a result that does not read.
fn sweep(bases: &[String], merge: impl Fn(&str, &str, &str) -> (String, usize)) {
    let versions = versions();
    let empty = choice("");
    for base in bases {
        for (at, ours) in versions.iter().enumerate() {
            for theirs in &versions[at..] {
                let (one, count) = merge(base, ours, theirs);
                let (other, swapped) = merge(base, theirs, ours);
                let shown = || format!("{base}\n{ours}\n{theirs}\n{one}\n{other}");
                // A record that base lacks is of ours' kind, so its conflicts follow the direction.
                assert!(count == swapped || *base == empty, "{}", shown());
                assert_eq!([idle(&one), idle(&other)], [[""; 0]; 2], "{}", shown());
                let told = [&one, &other].map(|merged| tells_kind(base, [ours, theirs], merged));
                assert_eq!(told, [true; 2], "{}", shown());
            }
        }
    }
}

#[test]
fn every_change_of_kind_or_variant_merges_with_the_same_conflicts_in_either_direction() {
    let mut bases = versions();
    bases.push(choice(""));
    sweep(&bases, |base, ours, theirs| {
        merged_at(CHOICE, base, ours, theirs)
    });
}

#[test]
fn every_change_of_kind_or_variant_merges_where_both_sides_deleted_the_subject() {
    let bases = [about(DELETED), consequence("cost", "S.", Some(DELETED))];
    sweep(&bases, |base, ours, theirs| {
        let merged = trees_merged(base, ours, theirs);
        (file(&merged, CHOICE), merged.conflicts)
    });
}

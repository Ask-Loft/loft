//! The flag a spec diff's measure raises: a spec diff of an Assembly with no split that measures L
//! or XL calls for a split, with its size; a main Assembly's spec diff calls for a change of its
//! split where a part of it measures L or XL, naming each such part with its size, and not for its
//! own size. A sub-assembly's spec diff is measured by none, so it raises none.

use yardlog::YardLog;
use yardlog::assembly::answered::Touch;
use yardlog::assembly::sizing::measure::{Flag, Whose};
use yardlog::record::datum::Datum;
use yardlog::record::intent::Size;

use super::measure::{answering, numbered, spec_diff};
use crate::assembly::documents::parts::{answer, main_at_specify};
use crate::assembly::{pass, started};

/// The flag the spec diff `report` of the Assembly whose Yard Log is `log` raises, by its agreed
/// intent, the answer `named` following it where one is given.
fn flag<'a>(
    log: &'a YardLog,
    report: &Datum,
    named: Option<&[(u32, &[&str])]>,
) -> Option<Flag<'a>> {
    let named = named.map(answer);
    answering(log, report, named.as_ref()).unwrap().flag
}

/// The flag that the spec diff of the main Assembly whose Yard Log is `log`, [`main_at_specify`]'s,
/// raises, where it changes `shelf` Features that the answer names under the shelf's aim, then
/// `door` named under the door's, then `own` that it names under no aim.
fn main_flag(log: &YardLog, [shelf, door, own]: [usize; 3]) -> Option<Flag<'_>> {
    let all = u32::try_from(shelf + door + own).unwrap();
    let report = spec_diff(&[("feature", all, Touch::Changed)]);
    let keys: Vec<String> = (0..shelf + door).map(numbered).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (shelf, door) = keys.split_at(shelf);
    flag(log, &report, Some(&[(1, shelf), (2, door)]))
}

/// The shelf's part, which the split gives the size M.
const SHELF: Whose<'static> = Whose::Sub {
    number: 1,
    name: Some("The shelf"),
    planned: Some(Size::Medium),
};

#[test]
fn a_spec_diff_with_no_split_is_flagged_as_calling_for_a_split_where_it_measures_l_or_xl_only() {
    let mut log = started();
    pass(&mut log, "order", "intent-agreed", 1);
    let cases = [
        (("feature", 1), None),
        (("feature", 3), None),
        (("criterion", 54), None),
        (("feature", 4), Some(Flag::Split(Size::Large))),
        (("criterion", 55), Some(Flag::Split(Size::Large))),
        (("requirement", 31), Some(Flag::Split(Size::ExtraLarge))),
        (("feature", 7), Some(Flag::Split(Size::ExtraLarge))),
    ];
    for ((kind, count), expected) in cases {
        let report = spec_diff(&[(kind, count, Touch::Added)]);
        assert_eq!(flag(&log, &report, None), expected, "{count} of {kind}");
        let named: [(u32, &[&str]); 1] = [(1, &[])];
        let followed = flag(&log, &report, Some(&named));
        assert_eq!(followed, expected, "{count} of {kind}, an answer following");
    }
    // With no intent known, as once a return to Order unpassed the intent, it calls for nothing.
    let report = spec_diff(&[("feature", 7, Touch::Added)]);
    assert_eq!(flag(&started(), &report, None), None, "no intent is known");
}

#[test]
fn a_main_s_spec_diff_that_measures_l_or_xl_is_not_flagged_while_none_of_its_parts_does() {
    let log = main_at_specify();
    assert_eq!(main_flag(&log, [2, 2, 0]), None, "L whole, M parts");
    assert_eq!(
        main_flag(&log, [3, 3, 1]),
        None,
        "XL whole, M, M and S parts"
    );
    let report = spec_diff(&[("feature", 7, Touch::Changed)]);
    assert_eq!(flag(&log, &report, None), None, "no answer follows it");
    assert_eq!(
        main_flag(&log, [4, 0, 0]),
        Some(Flag::ChangeOfSplit(vec![(SHELF, Size::Large)]))
    );
}

#[test]
fn the_flag_names_a_sub_assembly_s_part_by_its_number_and_name_and_the_main_s_own_as_the_main_s() {
    let log = main_at_specify();
    let raised = vec![(SHELF, Size::ExtraLarge), (Whose::Main, Size::Large)];
    assert_eq!(
        main_flag(&log, [7, 1, 4]),
        Some(Flag::ChangeOfSplit(raised))
    );
    let door = Whose::Sub {
        number: 2,
        name: Some("The door"),
        planned: Some(Size::Medium),
    };
    assert_eq!(
        main_flag(&log, [1, 4, 0]),
        Some(Flag::ChangeOfSplit(vec![(door, Size::Large)]))
    );
}

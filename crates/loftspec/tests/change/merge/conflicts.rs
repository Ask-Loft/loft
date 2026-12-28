//! Conflict set membership ignores side order. The record that represents a conflict still
//! names the sides of the merge that found it.

use crate::common::merge::merged_at;

const KEY: &str = "00000000-0000-7000-8000-00000000001e";
const FORWARD: &str = "    - field: definition
      base: \"Base.\"
      ours: \"One.\"
      theirs: \"Two.\"
";
const REVERSE: &str = "    - field: definition
      base: \"Base.\"
      ours: \"Two.\"
      theirs: \"One.\"
";

fn tag(definition: &str, conflicts: &str) -> String {
    let mut tag = format!("- key: {KEY}\n  name: identity\n  definition: \"{definition}\"\n");
    if !conflicts.is_empty() {
        tag.push_str("  conflicts:\n");
        tag.push_str(conflicts);
    }
    tag
}

fn merge(base: &str, ours: &str, theirs: &str) -> (String, usize) {
    merged_at("tags.yaml", base, ours, theirs)
}

#[test]
fn changing_a_field_to_its_two_recorded_values_writes_one_conflict_with_the_current_sides() {
    let base = tag("Base.", FORWARD);
    let one = tag("One.", FORWARD);
    let two = tag("Two.", FORWARD);
    assert_eq!(merge(&base, &one, &two), (base.clone(), 1));
    assert_eq!(merge(&base, &two, &one), (tag("Base.", REVERSE), 1));
}

#[test]
fn a_rediscovered_conflict_keeps_its_place_before_a_different_base() {
    let other = FORWARD.replace("Base.", "Earlier.");
    let held = format!("{FORWARD}{other}");
    let base = tag("Base.", &held);
    let ours = tag("Two.", &held);
    let theirs = tag("One.", &held);
    let expected = tag("Base.", &format!("{REVERSE}{other}"));
    assert_eq!(merge(&base, &ours, &theirs), (expected.clone(), 2));
    assert_eq!(merge(&base, &expected, &expected), (expected, 2));
}

#[test]
fn mirrored_conflicts_carried_from_either_input_keep_the_first_copy_from_ours_then_theirs() {
    let base = tag("Base.", "");
    for (first, second) in [(FORWARD, REVERSE), (REVERSE, FORWARD)] {
        let ours = tag("Base.", first);
        let theirs = tag("Base.", second);
        let both = tag("Base.", &format!("{first}{second}"));
        for (left, right) in [(&ours, &theirs), (&base, &both), (&both, &base)] {
            assert_eq!(merge(&base, left, right), (ours.clone(), 1));
        }
        assert_eq!(merge("", &both, ""), (ours, 1));
    }
}

#[test]
fn removing_a_conflict_survives_a_side_swap_unless_the_field_conflicts_again() {
    let base = tag("Base.", FORWARD);
    let settled = tag("One.", "");
    let mirrored = tag("Base.", REVERSE);
    let changed = tag("Two.", REVERSE);
    for (ours, theirs) in [(&settled, &mirrored), (&mirrored, &settled)] {
        assert_eq!(merge(&base, ours, theirs), (settled.clone(), 0));
    }
    assert_eq!(merge(&base, &settled, &changed), (base.clone(), 1));
    assert_eq!(merge(&base, &changed, &settled), (mirrored.clone(), 1));
    assert_eq!(merge(&base, &base, &mirrored), (mirrored, 1));
}

#[test]
fn a_swap_on_either_or_both_sides_keeps_the_changed_conflict_id_and_settlement() {
    use crate::common::merge::settle::{merge as merge_documents, over};
    use crate::common::merge::tree::{edited, requirement_4};
    use crate::common::small_document;
    use loftspec::change::settle::{Settlement, settle};

    let start = small_document();
    let one = edited(&start, "One.");
    let two = edited(&start, "Two.");
    let base = merge_documents(&start, &one, &two);
    let swapped = merge_documents(&start, &two, &one);
    let id = over(&swapped, "body").id();
    assert_ne!(id, over(&base, "body").id());
    for (ours, theirs) in [(&base, &swapped), (&swapped, &base), (&swapped, &swapped)] {
        let merged = merge_documents(&base, ours, theirs);
        assert_eq!(over(&merged, "body").id(), id);
        let mut settled = settle(&merged, id, &Settlement::Ours).unwrap();
        assert_eq!(
            requirement_4(&mut settled).details.body.as_deref(),
            Some("Two.")
        );
    }
}

#[test]
fn a_carried_swap_keeps_its_place_before_another_dispute_on_the_same_field() {
    let other = FORWARD.replace("Base.", "Earlier.");
    let base = tag("Base.", &format!("{FORWARD}{other}"));
    let changed = tag("Base.", &format!("{REVERSE}{other}"));
    let both = tag("Base.", &format!("{FORWARD}{REVERSE}{other}"));
    for (ours, theirs) in [
        (&base, &changed),
        (&changed, &base),
        (&both, &changed),
        (&changed, &both),
    ] {
        assert_eq!(merge(&both, ours, theirs), (changed.clone(), 2));
    }
    assert_eq!(merge(&both, &both, &both), (base, 2));
}

#[test]
fn exchanging_conflict_sides_changes_the_record_against_deletion() {
    let base = tag("Base.", FORWARD);
    let changed = tag("Base.", REVERSE);
    let (text, count) = merge(&base, &changed, "");
    assert_eq!(count, 2, "{text}");
    assert!(text.starts_with(&changed), "{text}");
    assert!(
        text.ends_with(&format!(
            "    - field: record\n      base: {KEY}\n      ours: {KEY}\n      theirs: null\n"
        )),
        "{text}"
    );
}

#[test]
fn a_record_conflict_swaps_a_deleted_side_but_distinguishes_it_from_an_absent_side() {
    let base = tag("Base.", "");
    let forward =
        format!("    - field: record\n      base: {KEY}\n      ours: null\n      theirs: {KEY}\n");
    let reverse =
        format!("    - field: record\n      base: {KEY}\n      ours: {KEY}\n      theirs: null\n");
    let absent = reverse.replace("      theirs: null\n", "");
    let held = tag("Edited.", &forward);
    assert_eq!(merge(&base, &held, ""), (tag("Edited.", &reverse), 1));
    assert_eq!(
        merge(&base, "", &tag("Edited.", &reverse)),
        (held.clone(), 1)
    );
    assert_eq!(merge(&base, &held, &tag("Edited.", &absent)).1, 2);
}

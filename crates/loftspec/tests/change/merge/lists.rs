//! The merge of one file across records and lists (F-32, F-33): a record moved to another
//! parent matched by its key, a list of values both sides reordered or added to apart, and a
//! merged file read back.

use crate::common::merge::{CRITERIA, feature, merged, read_back, shall, three_requirements, with};
use crate::common::text::FEATURE;

/// A criterion added after the first Requirement's criterion.
const ADDED: &str = "      - key: 00000000-0000-7000-8000-0000000000aa
        name: \"A minted key is version 7.\"
";

/// The Feature with its tags `tags`, in that order.
fn tagged(tags: &[&str]) -> String {
    let body = "body: \"Keys address nodes.\"\n";
    let list = listed("  ", tags);
    with(&feature(), &[(body, &format!("{body}tags:\n{list}"))])
}

/// The tags each side of a four-tag list gives: base, then ours and theirs, each of which moved
/// the first tag to another place.
const BASE_TAGS: [&str; 4] = ["alpha", "beta", "gamma", "delta"];
const OUR_TAGS: [&str; 4] = ["beta", "gamma", "alpha", "delta"];
const THEIR_TAGS: [&str; 4] = ["beta", "gamma", "delta", "alpha"];

/// A YAML list of `tags` at `indent`.
fn listed(indent: &str, tags: &[&str]) -> String {
    tags.iter()
        .flat_map(|tag| [indent, "- ", tag, "\n"])
        .collect()
}

/// The conflict over the tags a merge writes last in the file, with each side's list.
fn tags_conflict(base: &[&str], ours: &[&str], theirs: &[&str]) -> String {
    format!(
        "conflicts:\n  - field: tags\n    base:\n{}    ours:\n{}    theirs:\n{}",
        listed("      ", base),
        listed("      ", ours),
        listed("      ", theirs),
    )
}

/// The Feature's tags, `tags` in that order, as the merged file writes them.
fn tags_kept(tags: &[&str]) -> String {
    format!(
        "body: \"Keys address nodes.\"\ntags:\n{}realizes:\n",
        listed("  ", tags)
    )
}

#[test]
fn a_record_moved_to_another_parent_is_matched_with_its_base_record_by_its_key() {
    let base = three_requirements();
    let second_shall = &shall("c2");
    let name = "name: \"Every node record carries a `key` field.\"\n";
    let renamed = "name: \"Every node record carries one key.\"\n";
    let bodied = format!("{name}        body: \"Minted keys too.\"\n");
    let ours = with(
        &base,
        &[
            (CRITERIA, ""),
            (second_shall, &format!("{second_shall}{CRITERIA}")),
            (name, renamed),
        ],
    );
    let theirs = with(
        &base,
        &[(CRITERIA, &format!("{CRITERIA}{ADDED}")), (name, &bodied)],
    );
    let (text, conflicts) = merged(&base, &ours, &theirs);
    let first = "      shall: \"write a key on every node.\"\n    criteria:\n";
    assert!(
        text.contains(&format!("{first}{ADDED}")),
        "the base parent keeps only the other side's insertion: {text}"
    );
    let moved = with(CRITERIA, &[(name, &bodied.replace(name, renamed))]);
    assert!(
        text.contains(&format!("{second_shall}{moved}")),
        "the new parent holds the record, with both sides' edits: {text}"
    );
    assert_eq!(text.matches("000000000005\n").count(), 1, "{text}");
    assert_eq!(conflicts, 0);
    read_back(FEATURE, &text);
}

#[test]
fn a_merged_record_that_keeps_its_base_variant_is_read_back_without_a_read_error() {
    let base = feature();
    let ours = with(
        &base,
        &[(
            "form: ubiquitous\n",
            "form: state_driven\n      while: \"a key exists\"\n",
        )],
    );
    let theirs = with(
        &base,
        &[(
            "form: ubiquitous\n",
            "form: event_driven\n      when: \"a node is written\"\n",
        )],
    );
    let (text, conflicts) = merged(&base, &ours, &theirs);
    assert!(conflicts > 0, "{text}");
    read_back(FEATURE, &text);

    // The tentative form conflict is discarded when the merged statement has no variant.
    // Only the fallback's conflicts should update the carried records.
    let old = merged(&base, &theirs, &ours).0;
    let (_, after) = old.split_once(CRITERIA).unwrap();
    let (held, _) = after.split_once("qualityAttributes:").unwrap();
    let carrying = with(&ours, &[(CRITERIA, &format!("{CRITERIA}{held}"))]);
    assert_eq!(merged(&base, &carrying, &theirs), (text, conflicts));
}

#[test]
fn a_value_both_sides_move_apart_gives_one_conflict_holding_each_side_s_whole_list() {
    let (text, conflicts) = merged(
        &tagged(&BASE_TAGS),
        &tagged(&OUR_TAGS),
        &tagged(&THEIR_TAGS),
    );
    assert_eq!(conflicts, 1, "{text}");
    let conflict = tags_conflict(&BASE_TAGS, &OUR_TAGS, &THEIR_TAGS);
    assert!(text.ends_with(&conflict), "{text}");
}

#[test]
fn a_list_of_values_both_sides_reorder_apart_keeps_its_base_order() {
    let (text, _) = merged(
        &tagged(&BASE_TAGS),
        &tagged(&OUR_TAGS),
        &tagged(&THEIR_TAGS),
    );
    assert!(text.contains(&tags_kept(&BASE_TAGS)), "{text}");
}

/// The tags each side gives where both add `gamma` to a two-tag list, ours first and theirs
/// right after `beta`: right after a different value on each side.
const SHARED_TAGS: [&str; 2] = ["alpha", "beta"];
const OURS_GAMMA_FIRST: [&str; 3] = ["gamma", "alpha", "beta"];
const THEIRS_GAMMA_LAST: [&str; 3] = ["alpha", "beta", "gamma"];

#[test]
fn a_value_both_sides_add_right_after_different_values_gives_one_conflict_holding_each_side_s_whole_list()
 {
    let (text, conflicts) = merged(
        &tagged(&SHARED_TAGS),
        &tagged(&OURS_GAMMA_FIRST),
        &tagged(&THEIRS_GAMMA_LAST),
    );
    assert_eq!(conflicts, 1, "{text}");
    let conflict = tags_conflict(&SHARED_TAGS, &OURS_GAMMA_FIRST, &THEIRS_GAMMA_LAST);
    assert!(text.ends_with(&conflict), "{text}");
}

#[test]
fn a_value_both_sides_add_right_after_different_values_stands_where_ours_put_it() {
    let (text, conflicts) = merged(
        &tagged(&SHARED_TAGS),
        &tagged(&OURS_GAMMA_FIRST),
        &tagged(&THEIRS_GAMMA_LAST),
    );
    assert_eq!(conflicts, 1, "{text}");
    assert!(text.contains(&tags_kept(&OURS_GAMMA_FIRST)), "{text}");
}

#[test]
fn a_value_both_sides_add_right_after_the_same_value_is_kept_once_without_a_conflict() {
    let ours = ["beta", "alpha", "gamma"];
    let (text, conflicts) = merged(
        &tagged(&SHARED_TAGS),
        &tagged(&ours),
        &tagged(&["alpha", "gamma", "beta"]),
    );
    assert_eq!(conflicts, 0, "{text}");
    assert!(text.contains(&tags_kept(&ours)), "{text}");
}

#[test]
fn two_values_both_sides_add_in_opposite_orders_give_one_conflict_over_the_list() {
    let (ours, theirs) = (["zeta", "gamma", "delta"], ["zeta", "delta", "gamma"]);
    let (text, conflicts) = merged(&tagged(&["zeta"]), &tagged(&ours), &tagged(&theirs));
    assert_eq!(conflicts, 1, "{text}");
    assert!(
        text.ends_with(&tags_conflict(&["zeta"], &ours, &theirs)),
        "{text}"
    );
}

#[test]
fn a_value_both_sides_add_right_after_different_values_conflicts_even_where_the_orders_agree() {
    let ours = ["alpha", "delta", "gamma", "beta"];
    let theirs = ["alpha", "gamma", "beta"];
    let (text, conflicts) = merged(&tagged(&SHARED_TAGS), &tagged(&ours), &tagged(&theirs));
    assert_eq!(conflicts, 1, "{text}");
    assert!(
        text.ends_with(&tags_conflict(&SHARED_TAGS, &ours, &theirs)),
        "{text}"
    );
}

#[test]
fn a_list_conflict_the_merge_writes_again_is_written_once_beside_the_one_ours_carries() {
    let (base, theirs) = (tagged(&SHARED_TAGS), tagged(&THEIRS_GAMMA_LAST));
    let (first, _) = merged(&base, &tagged(&OURS_GAMMA_FIRST), &theirs);
    let (again, conflicts) = merged(&base, &first, &theirs);
    assert_eq!(conflicts, 1, "{again}");
    let conflict = tags_conflict(&SHARED_TAGS, &OURS_GAMMA_FIRST, &THEIRS_GAMMA_LAST);
    assert!(again.ends_with(&conflict), "{again}");
}

#[test]
fn a_rediscovered_list_conflict_swaps_whole_lists_without_reordering_their_items() {
    let base = tagged(&BASE_TAGS);
    for (ours, theirs) in [(OUR_TAGS, THEIR_TAGS), (THEIR_TAGS, OUR_TAGS)] {
        let old = tags_conflict(&BASE_TAGS, &theirs, &ours);
        let carrying = format!("{}{old}", tagged(&ours));
        let (text, count) = merged(&base, &carrying, &tagged(&theirs));
        assert_eq!(count, 1, "{text}");
        assert!(
            text.ends_with(&tags_conflict(&BASE_TAGS, &ours, &theirs)),
            "{text}"
        );
    }
}

#[test]
fn changing_only_the_order_within_one_list_alternative_keeps_both_conflicts() {
    let base = tagged(&BASE_TAGS);
    let first = tags_conflict(&BASE_TAGS, &OUR_TAGS, &THEIR_TAGS);
    let other = tags_conflict(&BASE_TAGS, &OUR_TAGS, &["delta", "gamma", "beta", "alpha"]);
    let (text, count) = merged(&base, &format!("{base}{first}"), &format!("{base}{other}"));
    assert_eq!(count, 2, "{text}");
    assert!(
        text.ends_with(&format!(
            "{first}{}",
            other.trim_start_matches("conflicts:\n")
        )),
        "{text}"
    );
}

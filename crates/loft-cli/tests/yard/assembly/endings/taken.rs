//! A base branch that took over an Assembly's own commits unchanged, as a fast-forward does: the
//! merge Yard Client records is the newest commit that both the base branch and the Assembly's head
//! hold, at the last change its Yard Log holds. It is told from a merge commit by how Yard Log
//! reached the head and the base branch, never by when.

use software_plant::Clock;

use super::{
    CUT, NOTE, approved_to_ship, fast_forwarded, last_cycle, merging, on_its_base, page_read,
    paths, published, read_at, taken_over,
};
use crate::common::EPOCH;
use crate::common::yard::on_head;
use crate::yard::assembly::{STARTED, commit};

/// The Assembly's own commit that brought in its Yard Log, made before the cycle under way.
const OWN: (&str, u64) = ("a0a0a0a", EPOCH - 100);

#[test]
fn a_branch_the_base_took_over_unchanged_records_the_newest_commit_both_hold_at_the_last_change() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    fast_forwarded(&mut yard, OWN, STARTED);
    let read = read_at(&mut yard, 5_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z");
    assert_eq!(merged["source"], "base");
    assert_eq!(last_cycle(&read)["atWork"], 600);
}

#[test]
fn a_branch_rebased_in_the_cycle_under_way_then_taken_over_unchanged_records_no_merge_commit() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    // The rebase made the branch's commit that brings in Yard Log anew, after the cycle started.
    let rebased = "d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";
    commit(&mut yard, rebased, EPOCH + 300, "rebased", "README.md");
    fast_forwarded(&mut yard, (rebased, EPOCH + 300), rebased);
    let read = read_at(&mut yard, 5_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], rebased, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z", "{merged}");
    assert_eq!(last_cycle(&read)["atWork"], 600);
}

#[test]
fn a_commit_made_on_the_branch_after_the_base_took_it_over_is_not_the_merge() {
    let mut yard = approved_to_ship();
    let branch = paths(&yard).branch;
    fast_forwarded(&mut yard, OWN, STARTED);
    let after = "e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1e1";
    yard.git = (yard.git.clone())
        .descending(after, &[STARTED])
        .at_tip(&branch, after);
    commit(
        &mut yard,
        after,
        EPOCH + 900,
        "after the merge",
        "README.md",
    );
    let read = read_at(&mut yard, 5_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
    let ship = last_cycle(&read);
    assert_eq!(ship["end"]["head"], after, "the cycle ends at the head");
}

#[test]
fn a_merge_commit_the_branch_reaches_after_the_base_was_merged_back_stays_the_merge() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    // The base branch merged the branch and was merged back into it: the head holds the merge
    // commit, yet Yard Log reached it through the branch's own.
    let (merge, back) = ("5e5e5e5", "b1b1b1b");
    fast_forwarded(&mut yard, OWN, STARTED);
    yard.git = merging(yard.git.clone(), &paths, merge, EPOCH + 3_600)
        .descending(merge, &[CUT, STARTED])
        .descending(back, &[STARTED, merge])
        .at_tip(&paths.base, merge)
        .at_tip(&paths.branch, back);
    let read = read_at(&mut yard, 7_200);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], merge, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T01:00:00Z", "{merged}");
    assert_eq!(last_cycle(&read)["atWork"], 3_600);
}

#[test]
fn a_merge_commit_the_branch_took_over_unchanged_stays_the_merge() {
    let mut yard = approved_to_ship();
    // The base branch merged the branch, which then took over the merge commit: Yard Log reached
    // both through that commit, which the head the cycle recorded does not hold.
    let merge = "5e5e5e5";
    fast_forwarded(&mut yard, (merge, EPOCH + 3_600), merge);
    yard.git = (yard.git.clone())
        .descending(merge, &[CUT, STARTED])
        .descending(STARTED, &[CUT]);
    let read = read_at(&mut yard, 7_200);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], merge, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T01:00:00Z", "{merged}");
    assert_eq!(last_cycle(&read)["atWork"], 3_600);
}

#[test]
fn a_branch_that_pulled_yard_log_in_with_a_merge_before_the_cycle_is_one_the_base_took_over() {
    let mut yard = approved_to_ship();
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    // A pull merged in another clone's commit that brought in Yard Log, before the head the cycle
    // recorded; the base branch then took the branch over.
    let (pull, took) = ("6f6f6f6", "c1c1c1c");
    fast_forwarded(&mut yard, (pull, 1_699_999_000), took);
    yard.git = (yard.git.clone())
        .descending(pull, &[CUT, "a0a0a0a"])
        .descending(STARTED, &[pull])
        .descending(took, &[STARTED]);
    let read = read_at(&mut yard, 5_000);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], took, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z", "{merged}");
}

#[test]
fn a_publish_from_the_base_branch_after_a_fast_forward_records_the_newest_commit_both_hold() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    yard.clock = Clock::fixed(EPOCH + 600);
    assert_eq!(yard.write("s1", NOTE, &[])["outcome"], "written");
    let base = on_head(&paths.base).with_branch(&paths.branch);
    let took = "c1c1c1c";
    // Other work lands on the base branch after the fast-forward.
    let later = "ba5eba5eba5eba5eba5eba5eba5eba5eba5eba5e";
    yard.git = taken_over(base, &paths, OWN, &paths.branch, took)
        .descending(later, &[took])
        .at_tip(&paths.base, later);
    commit(&mut yard, later, 1_767_229_000, "later work", "README.md");
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], took, "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:10:00Z");
}

#[test]
fn a_publish_after_the_assembly_s_branch_was_deleted_takes_the_head_its_cycle_recorded() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    let recorded = last_cycle(&yard.read("s1", &[]))["head"].clone();
    assert_eq!(recorded, STARTED, "the cycle under way recorded its head");
    // The repository holds no branch of the Assembly's any more.
    yard.git = taken_over(on_head(&paths.base), &paths, OWN, STARTED, STARTED);
    // The tree on the base branch has the commit it took over checked out.
    commit(&mut yard, STARTED, 1_700_000_000, "start", "README.md");
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
}

#[test]
fn a_publish_in_a_clone_that_holds_neither_the_branch_nor_its_recorded_head_records_the_merge() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    let recorded = last_cycle(&yard.read("s1", &[]))["head"].clone();
    assert_eq!(
        recorded, STARTED,
        "the cycle under way recorded a full commit id"
    );
    // A clone made after the branch was deleted holds the squash on its base branch alone.
    on_its_base(&mut yard, &paths, "d5d5d5d", EPOCH + 700);
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], "d5d5d5d", "{merged}");
    assert_eq!(merged["mergedAt"], "2026-01-01T00:11:40Z", "{merged}");
}

#[test]
fn a_publish_takes_no_tag_named_as_the_assembly_s_deleted_branch_for_its_head() {
    let mut yard = approved_to_ship();
    let paths = paths(&yard);
    let deleted = taken_over(on_head(&paths.base), &paths, OWN, STARTED, STARTED);
    // A tag that git reads by the branch's name, which is no local branch, on a later commit that
    // the base branch holds too.
    let tagged = "c1c1c1c";
    yard.git = taken_over(deleted, &paths, OWN, &paths.branch, tagged)
        .descending(tagged, &[STARTED])
        .descending(STARTED, &[OWN.0]);
    commit(&mut yard, STARTED, 1_700_000_000, "start", "README.md");
    yard.clock = Clock::fixed(EPOCH + 4_000);
    published(&yard, &paths.branch);
    let read = page_read(&yard, &paths.branch);
    let merged = &read["yardLog"]["assembly"]["merged"];
    assert_eq!(merged["commit"], STARTED, "{merged}");
}

//! A merge Yard Client sees on the base branch: where the base branch holds an Assembly's Yard
//! Log and its merge is not recorded, the merge is recorded as git gives it, the cycle ends as
//! merged and Yard Log is closed, an agent's earlier close kept; an Assembly whose last pull
//! request is recorded open leaves the merge to its agent.

use yardlog::assembly::figures::last_change;
use yardlog::query::{self, State};
use yardlog::record::assembly::Ending;
use yardlog::record::body::{Loft, View};
use yardlog::write::published;
use yardlog::write::respond::close;
use yardlog::write::settle::settle;
use yardlog::write::ship::{
    MergeSource, Pull, PullState, Unshipped, awaits_merge, closed_by_seen_merge, drop,
    merge_from_base, pull, seen, source,
};
use yardlog::{Time, YardLog};

use super::{approved, merged_pull, pull as forge, refuses, sent_back, tag};
use crate::assembly::cycles::planned;
use crate::assembly::{facts, send};
use crate::common::{ada, at, main_agent, opened, recorded};

/// When the cycle under way started.
fn under_way(log: &YardLog) -> Time {
    log.assembly().unwrap().current().unwrap().act.at
}

/// Records in `log` the merge `commit` at `merged` seconds, seen on the base branch by the person
/// at `seconds`.
fn see(log: &mut YardLog, commit: &str, merged: u64, seconds: u64) -> Option<u64> {
    let merge = (commit.to_owned(), at(merged));
    seen(log, merge, (ada(), at(seconds)), &facts())
}

#[test]
fn a_merge_or_a_squash_is_its_merge_commit_at_its_committer_time_whenever_it_was_made() {
    let log = approved();
    let squash = ("m1".to_owned(), at(30));
    assert_eq!(merge_from_base(&log, (squash.clone(), None)), squash);
    let early = ("m0".to_owned(), at(0));
    assert!(at(0) < under_way(&log), "made before the cycle under way");
    assert_eq!(merge_from_base(&log, (early.clone(), None)), early);
}

#[test]
fn a_branch_the_base_took_over_records_the_commit_both_hold_at_the_last_change() {
    let log = approved();
    let last = last_change(&log);
    assert!(
        under_way(&log) <= last,
        "the last change is in the cycle under way"
    );
    let took = || Some("h1".to_owned());
    let own = ("c0".to_owned(), at(0));
    // Rebased in the cycle under way, the branch's commit that added Yard Log is newer than it.
    let rebased = ("c9".to_owned(), under_way(&log));
    for arrival in [own, rebased] {
        let merge = merge_from_base(&log, (arrival, took()));
        assert_eq!(merge, ("h1".to_owned(), last));
    }
}

#[test]
fn a_merge_seen_on_the_base_branch_ends_the_cycle_as_merged_and_closes_yard_log() {
    let mut log = approved();
    send(&mut log, &tag(), 20);
    assert!(awaits_merge(&log));
    let revision = see(&mut log, "m1", 30, 40).unwrap();
    assert_eq!(revision, log.root.revision);
    let assembly = log.assembly().unwrap();
    let merged = assembly.merged.as_ref().unwrap();
    assert_eq!((merged.commit.as_str(), merged.at), ("m1", Some(at(30))));
    assert_eq!((merged.act.at, &merged.act.actor), (at(40), &ada()));
    let end = assembly.current().unwrap().end.as_ref().unwrap();
    assert_eq!((&end.how, &end.act), (&Ending::Merged, &merged.act));
    assert_eq!(end.head.as_deref(), Some("c1"));
    assert_eq!(log.root.closed.as_ref(), Some(&merged.act));
    let asked = log.root.submissions.last().unwrap();
    assert_eq!(query::state_of(&log, asked), State::Withdrawn);
    assert_eq!(query::open_submissions(&log), []);
    assert!(closed_by_seen_merge(&log));
    assert_eq!(source(assembly), MergeSource::Base);
    assert!(!awaits_merge(&log), "the merge is recorded once");
    let before = log.clone();
    assert_eq!(see(&mut log, "m2", 50, 60), None);
    assert_eq!(log, before);
}

#[test]
fn yard_log_the_agent_closed_before_the_merge_keeps_the_agent_s_close() {
    let mut log = approved();
    close(&mut log, main_agent(), at(25)).unwrap();
    let closing = log.root.closed.clone();
    assert!(awaits_merge(&log));
    see(&mut log, "m1", 30, 40).unwrap();
    assert_eq!(log.root.closed, closing);
    let assembly = log.assembly().unwrap();
    assert!(assembly.merged.is_some());
    let end = assembly.current().unwrap().end.as_ref().unwrap();
    assert_eq!(end.how, Ending::Merged);
    assert!(!closed_by_seen_merge(&log));
}

#[test]
fn an_assembly_whose_last_pull_request_is_recorded_open_records_no_merge_from_the_base_branch() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    assert!(!awaits_merge(&log));
    let before = log.clone();
    assert_eq!(see(&mut log, "m1", 30, 40), None);
    assert_eq!(log, before);
    pull(&mut log, &forge("closed", 14), &facts()).unwrap();
    assert!(
        awaits_merge(&log),
        "a pull request closed unmerged leaves the merge to the base branch"
    );
}

#[test]
fn an_assembly_whose_agent_closed_yard_log_with_its_pull_request_recorded_open_records_the_merge() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    close(&mut log, main_agent(), at(25)).unwrap();
    assert!(
        awaits_merge(&log),
        "the agent that closed Yard Log might never come back to record the merge"
    );
    see(&mut log, "b1", 28, 40).unwrap();
    let merged = log.assembly().unwrap().merged.as_ref().unwrap();
    assert_eq!((merged.commit.as_str(), merged.at), ("b1", Some(at(28))));
    assert_eq!(source(log.assembly().unwrap()), MergeSource::Base);
    pull(&mut log, &merged_pull(50, None), &facts()).unwrap();
    let merged = log.assembly().unwrap().merged.as_ref().unwrap();
    assert_eq!(merged.commit, "m1", "a later forge record takes its place");
}

#[test]
fn a_pull_request_recorded_as_merged_takes_the_place_of_the_merge_the_base_branch_showed() {
    let mut log = approved();
    see(&mut log, "b1", 30, 40).unwrap();
    let closing = log.root.closed.clone();
    let seen_alone = log.clone();
    pull(&mut log, &merged_pull(50, Some(at(28))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    let merged = assembly.merged.as_ref().unwrap();
    assert_eq!((merged.commit.as_str(), merged.at), ("m1", Some(at(28))));
    assert_eq!(source(assembly), MergeSource::Forge);
    assert_eq!(
        log.root.closed, closing,
        "the merge closed Yard Log already"
    );
    assert!(closed_by_seen_merge(&log));
    for (given, why) in [
        (None, "a time the forge does not give keeps git's"),
        (Some(at(35)), "the base branch held the merge by then"),
    ] {
        let mut replaced = seen_alone.clone();
        pull(&mut replaced, &merged_pull(50, given), &facts()).unwrap();
        let merged = replaced.assembly().unwrap().merged.as_ref().unwrap();
        let taken = (merged.commit.as_str(), merged.at);
        assert_eq!(taken, ("m1", Some(at(30))), "{why}");
    }
    assert_eq!(
        pull(&mut log, &merged_pull(60, None), &facts()),
        Err(Unshipped::Shipped),
        "a merge the forge gave takes no other"
    );
}

#[test]
fn a_merged_pull_request_recorded_as_closed_takes_the_seen_merge_s_place_in_a_sent_back_assembly() {
    let mut log = sent_back("closed");
    see(&mut log, "b1", 30, 40).unwrap();
    let again = [forge("open", 45), forge("closed", 45)];
    refuses(&log, again, &Unshipped::Shipped);
    let closing = log.root.closed.clone();
    pull(&mut log, &merged_pull(50, Some(at(28))), &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    let merged = assembly.merged.as_ref().unwrap();
    assert_eq!((merged.commit.as_str(), merged.at), ("m1", Some(at(28))));
    assert_eq!(source(assembly), MergeSource::Forge);
    assert_eq!(log.root.closed, closing, "the merge closed it already");
}

#[test]
fn an_open_pull_request_can_be_closed_once_after_the_merge_the_base_branch_showed_which_stays() {
    let mut log = approved();
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    close(&mut log, main_agent(), at(25)).unwrap();
    see(&mut log, "b1", 30, 40).unwrap();
    let before = log.clone();
    let mut another = forge("closed", 50);
    another.number = 8;
    refuses(&log, [forge("open", 50), another], &Unshipped::Shipped);
    let (closing, revision) = pull(&mut log, &forge("closed", 50), &facts()).unwrap();
    assert_eq!(revision, log.root.revision);
    let (assembly, held) = (log.assembly().unwrap(), before.assembly().unwrap());
    let last = assembly.pulls.last().unwrap();
    assert_eq!((last.key, last.state.as_str()), (closing, "closed"));
    assert_eq!(assembly.merged, held.merged, "the merge stays");
    assert_eq!(assembly.cycles, held.cycles);
    assert_eq!(log.root.closed, before.root.closed);
    assert_eq!(source(assembly), MergeSource::Base);
    // A closed pull request is closed once.
    refuses(&log, [forge("closed", 60)], &Unshipped::Shipped);
    pull(&mut log, &merged_pull(70, Some(at(35))), &facts()).unwrap();
    assert_eq!(source(log.assembly().unwrap()), MergeSource::Forge);
}

#[test]
fn a_pull_request_in_any_state_recorded_in_yard_log_closed_while_ship_approval_had_not_passed_is_refused_once_the_base_branch_s_merge_is_recorded()
 {
    let agent_closed = || {
        let mut log = planned();
        close(&mut log, main_agent(), at(25)).unwrap();
        log
    };
    for (mut log, closed) in [
        (agent_closed(), "by its agent"),
        (planned(), "by the merge"),
    ] {
        see(&mut log, "b1", 28, 40).unwrap();
        assert!(log.is_closed(), "{closed}");
        let given = merged_pull(50, Some(at(28)));
        let recorded = [forge("open", 50), forge("closed", 50), given];
        refuses(&log, recorded, &Unshipped::ClosedUnapproved);
    }
}

#[test]
fn a_merge_the_base_branch_shows_as_a_pull_request_is_recorded_leaves_only_an_open_one_to_close() {
    let showing = |pull: Pull| Pull {
        shown: Some((("b1".to_owned(), at(30)), None)),
        ..pull
    };
    let mut log = approved();
    refuses(&log, [showing(forge("closed", 50))], &Unshipped::Shipped);
    pull(&mut log, &forge("open", 13), &facts()).unwrap();
    refuses(&log, [showing(forge("open", 50))], &Unshipped::Shipped);
    let (_, revision) = pull(&mut log, &showing(forge("closed", 50)), &facts()).unwrap();
    assert_eq!(revision, log.root.revision);
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.pulls.last().unwrap().state, "closed");
    let merged = assembly.merged.as_ref().unwrap();
    assert_eq!((merged.commit.as_str(), merged.at), ("b1", Some(at(30))));
    assert_eq!(source(assembly), MergeSource::Base);
    assert!(closed_by_seen_merge(&log));
}

#[test]
fn the_end_of_an_open_pull_request_is_taken_after_a_send_back_and_the_merge_the_base_branch_showed()
{
    let mut log = sent_back("open");
    close(&mut log, main_agent(), at(25)).unwrap();
    see(&mut log, "b1", 28, 40).unwrap();
    let commit = |log: &YardLog| {
        let assembly = log.assembly().unwrap();
        assembly.merged.as_ref().unwrap().commit.clone()
    };
    let mut closed = log.clone();
    pull(&mut closed, &forge("closed", 50), &facts()).unwrap();
    assert_eq!(commit(&closed), "b1", "the merge stays");
    pull(&mut log, &merged_pull(50, Some(at(28))), &facts()).unwrap();
    assert_eq!(commit(&log), "m1", "the forge's takes its place");
}

#[test]
fn a_merge_the_forge_gave_leaves_only_another_open_pull_request_to_close() {
    let mut log = approved();
    let mut second = forge("open", 13);
    second.number = 8;
    pull(&mut log, &second, &facts()).unwrap();
    pull(&mut log, &merged_pull(20, Some(at(19))), &facts()).unwrap();
    let merged = log.assembly().unwrap().merged.clone();
    // A merged pull request is not closed.
    refuses(&log, [forge("closed", 30)], &Unshipped::Shipped);
    second.state = PullState::Closed;
    pull(&mut log, &second, &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    assert_eq!(assembly.merged, merged, "the merge stays");
    assert_eq!(source(assembly), MergeSource::Forge);
}

#[test]
fn a_dropped_or_merged_assembly_and_a_plain_yard_log_await_no_merge() {
    let mut dropped = approved();
    drop(
        &mut dropped,
        "Not wanted.",
        (main_agent(), at(13)),
        &facts(),
    )
    .unwrap();
    assert!(!awaits_merge(&dropped));
    let mut merged = approved();
    pull(&mut merged, &merged_pull(13, None), &facts()).unwrap();
    assert!(!awaits_merge(&merged));
    assert_eq!(source(merged.assembly().unwrap()), MergeSource::Forge);
    assert!(!closed_by_seen_merge(&merged));
    assert!(!awaits_merge(&opened()));
}

#[test]
fn the_last_change_leaves_out_a_publish_recorded_on_another_branch() {
    let mut log = approved();
    close(&mut log, main_agent(), at(25)).unwrap();
    let (mut on_base, report) = recorded();
    on_base.branch = Some("develop".to_owned());
    let loft = Loft {
        view: View::Publish,
        note: None,
        base: None,
        decision: None,
        reasons: Vec::new(),
        recorded: on_base,
        report,
    };
    published::record(&mut log, loft, main_agent(), at(90)).unwrap();
    assert_eq!(last_change(&log), at(25));
}

#[test]
fn the_last_change_leaves_out_the_settling_of_a_merge_git_made() {
    let mut log = approved();
    let last = last_change(&log);
    log.root.unsettled_since = Some(log.root.revision);
    assert!(settle(&mut log, at(500), ada()).is_some());
    assert_eq!(last_change(&log), last);
}

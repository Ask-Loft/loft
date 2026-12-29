//! A merge Yard Client sees on the base branch: where the base branch holds an Assembly's Yard
//! Log and its merge is not recorded, the merge is recorded as git gives it, the cycle ends as
//! merged and Yard Log is closed, an agent's earlier close kept; an Assembly whose last pull
//! request is recorded open leaves the merge to its agent.

use serde_json::json;
use yardlog::assembly::figures::last_change;
use yardlog::query::{self, State};
use yardlog::record::assembly::Ending;
use yardlog::record::body::{Loft, View};
use yardlog::write::published;
use yardlog::write::respond::close;
use yardlog::write::settle::settle;
use yardlog::write::ship::{
    Pull, awaits_merge, closed_by_seen_merge, drop, merge_from_base, pull, seen, source,
};
use yardlog::{Actor, Time, YardLog};

use super::{approved, pull as forge};
use crate::assembly::{facts, send};
use crate::common::{at, main_agent, opened, recorded};

/// The person, whose read on the page records a merge.
fn ada() -> Actor {
    Actor::Person {
        name: "Ada".to_owned(),
        email: "ada@example.com".to_owned(),
    }
}

/// When the cycle under way started.
fn under_way(log: &YardLog) -> Time {
    log.assembly().unwrap().current().unwrap().act.at
}

#[test]
fn a_commit_that_added_yard_log_once_the_cycle_under_way_started_is_the_merge_at_its_time() {
    let log = approved();
    let head = || Some("h1".to_owned());
    let squash = ("m1".to_owned(), at(30));
    assert_eq!(merge_from_base(&log, squash.clone(), head()), squash);
    let start = under_way(&log);
    let at_start = ("m0".to_owned(), start);
    assert_eq!(merge_from_base(&log, at_start.clone(), head()), at_start);
}

#[test]
fn a_commit_that_added_yard_log_before_the_cycle_under_way_gives_the_head_at_the_last_change() {
    let log = approved();
    let last = last_change(&log);
    assert!(
        under_way(&log) <= last,
        "the last change is in the cycle under way"
    );
    let own = ("c0".to_owned(), at(0));
    assert_eq!(
        merge_from_base(&log, own.clone(), Some("h1".to_owned())),
        ("h1".to_owned(), last)
    );
    assert_eq!(merge_from_base(&log, own, None), ("c0".to_owned(), last));
}

#[test]
fn a_merge_seen_on_the_base_branch_ends_the_cycle_as_merged_and_closes_yard_log() {
    let mut log = approved();
    let question = json!([{"id": "q", "kind": "question", "stage": "ship", "prompt": "Tag it?",
        "header": "Tag", "options": [{"label": "Yes"}, {"label": "No"}]}]);
    send(&mut log, &question, 20);
    assert!(awaits_merge(&log));
    let merge = ("m1".to_owned(), at(30));
    let revision = seen(&mut log, merge, (ada(), at(40)), &facts()).unwrap();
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
    assert_eq!(source(assembly), "base");
    assert!(!awaits_merge(&log), "the merge is recorded once");
    let before = log.clone();
    let again = seen(
        &mut log,
        ("m2".to_owned(), at(50)),
        (ada(), at(60)),
        &facts(),
    );
    assert_eq!(again, None);
    assert_eq!(log, before);
}

#[test]
fn yard_log_the_agent_closed_before_the_merge_keeps_the_agent_s_close() {
    let mut log = approved();
    close(&mut log, main_agent(), at(25)).unwrap();
    let closing = log.root.closed.clone();
    assert!(awaits_merge(&log));
    seen(
        &mut log,
        ("m1".to_owned(), at(30)),
        (ada(), at(40)),
        &facts(),
    )
    .unwrap();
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
    let seen_now = seen(
        &mut log,
        ("m1".to_owned(), at(30)),
        (ada(), at(40)),
        &facts(),
    );
    assert_eq!(seen_now, None);
    assert_eq!(log, before);
    pull(&mut log, &forge("closed", 14), &facts()).unwrap();
    assert!(
        awaits_merge(&log),
        "a pull request closed unmerged leaves the merge to the base branch"
    );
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
    let given = Pull {
        merge: Some(("m1".to_owned(), None)),
        ..forge("merged", 13)
    };
    pull(&mut merged, &given, &facts()).unwrap();
    assert!(!awaits_merge(&merged));
    assert_eq!(source(merged.assembly().unwrap()), "forge");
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

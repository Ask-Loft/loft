//! The cycles an Assembly's tasks record through a merge of two copies, joined file by file as git
//! hands them to the driver: two Yard Logs opened apart are read though a task records a cycle the
//! result does not hold, and settling writes Build's tasks left to do again into the cycle under
//! way.

use std::collections::BTreeMap;

use serde_json::json;
use yardlog::codec::ROOT;
use yardlog::log::Version;
use yardlog::merge::merge_file;
use yardlog::record::body::{Body, Verdict};
use yardlog::record::keys::CycleKey;
use yardlog::write::back::back;
use yardlog::write::settle::settle;
use yardlog::{Actor, YardLog};

use crate::assembly::cycles::planned as assembled;
use crate::assembly::{asked, decide, facts, gated, send, view, work, write};
use crate::common::{at, context, handle, main_agent, other_session, planned};

fn files(log: &YardLog) -> BTreeMap<String, String> {
    log.files().into_iter().collect()
}

/// `ours` and `theirs` merged with no base, each file on its own.
fn merged(ours: &YardLog, theirs: &YardLog) -> YardLog {
    let (mut result, theirs) = (files(ours), files(theirs));
    for (name, text) in theirs {
        let joined = result.get(&name).map(|own| {
            merge_file(&name, None, own.as_bytes(), text.as_bytes()).expect("both copies read")
        });
        result.insert(name, joined.unwrap_or(text));
    }
    YardLog::read(result[ROOT].as_bytes(), |name| {
        result.get(name).map(|text| text.clone().into_bytes())
    })
    .unwrap_or_else(|error| panic!("the merged Yard Log does not read: {error}"))
}

/// Settles `log` at `seconds` as the main agent.
fn settled(log: &mut YardLog, seconds: u64) {
    settle(log, at(seconds), Actor::Agent(main_agent())).expect("the merge left it unsettled");
}

/// The versions of the task `work` of Build.
fn versions(log: &YardLog) -> &[Version] {
    &log.find(&handle("work")).unwrap().versions
}

/// The cycle of `log`'s Assembly under way, at `station`.
fn under_way(log: &YardLog, station: &str) -> CycleKey {
    let current = log.assembly().unwrap().current().unwrap();
    assert_eq!(current.station.as_str(), station);
    current.key
}

/// An Assembly at Build whose task `work` is open, and the copy of it that the person sent back to
/// Specify at 20 seconds.
fn sent_back() -> (YardLog, YardLog) {
    let base = assembled();
    let mut ours = base.clone();
    back(&mut ours, &asked("specify", "More.", 20), &facts()).unwrap();
    (base, ours)
}

/// [`sent_back`], whose second copy the approval of the specification took to Build again.
fn built_again() -> (YardLog, YardLog) {
    let (base, mut ours) = sent_back();
    let batch = json!([
        view("spec-view-again", "specify"),
        gated("spec-approved", "specify", "spec-approved", "Again.")
    ]);
    send(&mut ours, &batch, 22);
    decide(&mut ours, "spec-approved", Verdict::Approved, 23, &facts());
    (base, ours)
}

/// Another session makes the task `work` `state` in `log` at 55 seconds.
fn made(log: &mut YardLog, state: &str) {
    write(log, &json!([work(state)]), &context(&other_session(), 55));
}

#[test]
fn a_task_of_a_yard_log_opened_apart_keeps_the_cycle_it_records_though_the_merge_left_it_out() {
    let ours = assembled();
    let mut theirs = assembled();
    theirs.root.opened.at = at(1);
    let recorded = versions(&theirs)[0].cycle.unwrap();
    let mut log = merged(&ours, &theirs);
    let cycles = &log.assembly().unwrap().cycles;
    assert!(cycles.iter().all(|cycle| cycle.key != recorded));
    let kept = |log: &YardLog| {
        log.blocks()
            .any(|block| block.versions[0].cycle == Some(recorded))
    };
    assert!(kept(&log));
    settled(&mut log, 60);
    assert!(kept(&log), "settling rewrites no version");
    let current = under_way(&log, "build");
    let tasks: Vec<_> = log
        .blocks()
        .filter(|block| matches!(block.current().body, Body::Task(_)))
        .collect();
    assert_eq!(tasks.len(), 2, "each copy's task");
    for task in tasks {
        assert_eq!(task.current().cycle, Some(current), "{}", task.id);
    }
}

#[test]
fn an_assembly_s_tasks_are_read_though_the_plain_yard_log_opened_earlier_is_the_one_kept() {
    let mut plain = planned();
    plain.root.opened.at = at(0);
    let mut assembly = assembled();
    assembly.root.opened.at = at(1);
    let recorded = versions(&assembly)[0].cycle;
    let log = merged(&plain, &assembly);
    assert!(log.assembly().is_none());
    assert!(recorded.is_some());
    assert!(
        log.blocks()
            .any(|block| block.versions[0].cycle == recorded)
    );
}

#[test]
fn settling_writes_a_task_left_to_do_whose_latest_version_records_another_cycle_again() {
    let (mut theirs, ours) = built_again();
    made(&mut theirs, "active");
    let mut log = merged(&ours, &theirs);
    let current = under_way(&log, "build");
    let block = log.find(&handle("work")).unwrap();
    let (latest, count) = (block.current().clone(), block.versions.len());
    assert_ne!(latest.cycle, Some(current), "the merge alone leaves it");
    settled(&mut log, 60);
    let block = log.find(&handle("work")).unwrap();
    assert_eq!(block.versions.len(), count + 1);
    let again = block.current();
    assert_eq!(again.cycle, Some(current));
    assert_eq!(again.body, latest.body, "as it stands");
    assert_eq!(again.act, log.root.settlings.last().unwrap().act);
    assert_eq!(again.arrived, None, "it was written here");
}

#[test]
fn settling_writes_no_task_again_that_is_done_or_already_records_the_cycle_under_way() {
    let (mut theirs, ours) = built_again();
    let mut done = merged(&ours, &theirs);
    let count = versions(&done).len();
    settled(&mut done, 60);
    assert_eq!(
        versions(&done).len(),
        count,
        "it records that cycle already"
    );
    made(&mut theirs, "done");
    let mut done = merged(&ours, &theirs);
    settled(&mut done, 60);
    assert_eq!(versions(&done).len(), count + 1, "the version made done");
    let latest = done.find(&handle("work")).unwrap().current();
    assert_ne!(latest.cycle, Some(under_way(&done, "build")));
}

#[test]
fn settling_writes_no_task_again_while_the_cycle_under_way_is_at_another_station() {
    let (mut theirs, ours) = sent_back();
    made(&mut theirs, "active");
    let mut log = merged(&ours, &theirs);
    under_way(&log, "specify");
    let count = versions(&log).len();
    settled(&mut log, 60);
    assert_eq!(versions(&log).len(), count);
}

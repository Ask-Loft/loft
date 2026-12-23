//! The time of the key that the passport of an Assembly's Yard Log gives: that of the latest Act
//! its root holds, whichever record of the Assembly holds it.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::codec::ROOT;
use yardlog::codec::connected::state::of_root;
use yardlog::record::body::Verdict;
use yardlog::write::back::{Back, back};
use yardlog::write::pause::{Gap, Hold, carried_on, pause, resume};
use yardlog::write::respond;
use yardlog::write::ship::{Pull, drop, pull};

use super::{approved, pull as forge};
use crate::assembly::cycles::planned;
use crate::assembly::{decide, facts, move_to, rejection, send};
use crate::common::{at, handle, main_agent, other_session, person};

fn ada() -> (String, String) {
    ("Ada".to_owned(), "ada@example.com".to_owned())
}

/// Holds `log`, last changed at `seconds`, to the latest time its root's file gives anywhere, and
/// the key of its passport to that time.
fn holds(log: &YardLog, seconds: u64) {
    let files = log.files();
    let (_, root) = files.iter().find(|(name, _)| name == ROOT).unwrap();
    let times = root
        .match_indices("2026-10-22T")
        .map(|(n, _)| &root[n..n + 20]);
    assert_eq!(times.max(), Some(&*at(seconds).to_string()));
    let millis = format!("{:012x}", at(seconds).unix_seconds() * 1000);
    let key = of_root(&log.root).key.to_string().replace('-', "");
    assert_eq!(key[..12], millis, "the change at {seconds}");
}

#[test]
fn the_passport_s_key_holds_the_time_of_an_assembly_s_pause_resume_return_and_pull_request() {
    let mut log = approved();
    holds(&log, 12);
    let hold = |seconds| Hold {
        at: at(seconds),
        person: ada(),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
        reason: None,
    };
    pause(&mut log, &hold(20), &facts(), false).unwrap();
    holds(&log, 20);
    resume(&mut log, &hold(21), &facts(), false).unwrap();
    holds(&log, 21);
    let gap = Gap {
        since: at(22),
        at: at(30),
        agent: other_session(),
    };
    carried_on(&mut log, &gap, &facts());
    holds(&log, 30);
    pull(&mut log, &forge("open", 31), &facts()).unwrap();
    holds(&log, 31);
    let mut merged = log.clone();
    let returned = Back {
        to: "build".to_owned(),
        reason: "The shelf sags.".to_owned(),
        at: at(32),
        person: ada(),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
    };
    back(&mut log, &returned, &facts()).unwrap();
    holds(&log, 32);
    let merge = Pull {
        merge: Some(("m1".to_owned(), Some(at(32)))),
        ..forge("merged", 33)
    };
    pull(&mut merged, &merge, &facts()).unwrap();
    holds(&merged, 33);
}

#[test]
fn the_passport_s_key_holds_the_time_of_an_assembly_s_cycle_its_return_by_a_rejection_and_its_drop()
{
    let mut log = planned();
    holds(&log, 8);
    move_to(&mut log, "build", "qa", 9);
    holds(&log, 9);
    let summary = json!([{"id": "summary", "kind": "approval", "stage": "qa",
                          "title": "Summary", "markdown": "Every check passes."}]);
    send(&mut log, &summary, 10);
    holds(&log, 10);
    let mut approved = log.clone();
    decide(&mut approved, "summary", Verdict::Approved, 11, &facts());
    holds(&approved, 11);
    let block = log.find(&handle("summary")).unwrap().key;
    let rejected = rejection(block, Some("build"), Some("Redo it."));
    respond::answer_with(&mut log, &[rejected], &person(Channel::Page, 12), &facts()).unwrap();
    assert_eq!(log.assembly().unwrap().returns.len(), 1);
    holds(&log, 12);
    drop(&mut log, "Not needed.", (main_agent(), at(13)), &facts()).unwrap();
    holds(&log, 13);
}

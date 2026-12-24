//! Two copies of an Assembly's root merged: one `assembly` section, with every cycle, pause,
//! return and merge base either holds, and the earlier drop.

mod tasks;

use yardlog::merge::merge_root;
use yardlog::record::assembly::{Cycle, Dropped, MergeBase};
use yardlog::record::keys::CycleKey;
use yardlog::record::line::StationId;
use yardlog::{Act, Actor, YardLog};

use super::started;
use crate::common::{at, main_agent, other_session};

fn cycle(station: &str, seconds: u64, actor: Actor) -> Cycle {
    Cycle {
        key: CycleKey::mint(),
        station: StationId::parse(station).unwrap(),
        act: Act {
            at: at(seconds),
            revision: 2,
            actor,
        },
        head: None,
        end: None,
    }
}

fn dropped(seconds: u64, reason: &str) -> Dropped {
    Dropped {
        act: Act {
            at: at(seconds),
            revision: 3,
            actor: Actor::Agent(main_agent()),
        },
        reason: reason.to_owned(),
        head: None,
    }
}

fn copies() -> (YardLog, YardLog, YardLog) {
    let base = started();
    (base.clone(), base.clone(), base)
}

#[test]
fn two_copies_of_one_assembly_merge_to_one_section_with_its_key_name_and_line() {
    let (base, ours, theirs) = copies();
    let merged = merge_root(Some(&base.root), &ours.root, &theirs.root);
    assert_eq!(merged.key, base.root.key);
    assert_eq!(merged.assembly, base.root.assembly);
}

#[test]
fn each_cycle_either_copy_holds_is_kept_once_and_the_later_one_is_current() {
    let (base, mut ours, mut theirs) = copies();
    let mine = cycle("specify", 20, Actor::Agent(main_agent()));
    let yours = cycle("specify", 30, Actor::Agent(other_session()));
    ours.root
        .assembly
        .as_mut()
        .unwrap()
        .cycles
        .push(mine.clone());
    theirs
        .root
        .assembly
        .as_mut()
        .unwrap()
        .cycles
        .push(yours.clone());
    let merged = merge_root(Some(&base.root), &ours.root, &theirs.root);
    let assembly = merged.assembly.unwrap();
    let keys: Vec<CycleKey> = assembly.cycles.iter().map(|cycle| cycle.key).collect();
    assert_eq!(
        keys,
        [base.assembly().unwrap().cycles[0].key, mine.key, yours.key]
    );
    assert_eq!(assembly.current().unwrap().key, yours.key);
}

#[test]
fn a_drop_either_copy_holds_is_kept_the_earlier_where_both_hold_one() {
    let (base, mut ours, mut theirs) = copies();
    theirs.root.assembly.as_mut().unwrap().dropped = Some(dropped(40, "later"));
    let merged = merge_root(Some(&base.root), &ours.root, &theirs.root);
    assert_eq!(merged.assembly.unwrap().dropped.unwrap().reason, "later");
    ours.root.assembly.as_mut().unwrap().dropped = Some(dropped(30, "earlier"));
    let merged = merge_root(Some(&base.root), &ours.root, &theirs.root);
    assert_eq!(merged.assembly.unwrap().dropped.unwrap().reason, "earlier");
}

#[test]
fn each_merge_base_either_copy_kept_is_kept_once_in_the_order_of_its_act() {
    let (base, mut ours, mut theirs) = copies();
    let kept = |seconds: u64, commit: &str| MergeBase {
        act: Act {
            at: at(seconds),
            revision: 2,
            actor: Actor::Agent(main_agent()),
        },
        commit: commit.to_owned(),
    };
    let first = kept(10, "aaaa");
    for copy in [&mut ours, &mut theirs] {
        copy.root.assembly.as_mut().unwrap().merge_bases = vec![first.clone()];
    }
    (ours.root.assembly.as_mut().unwrap().merge_bases).push(kept(30, "cccc"));
    (theirs.root.assembly.as_mut().unwrap().merge_bases).push(kept(20, "bbbb"));
    let merged = merge_root(Some(&base.root), &ours.root, &theirs.root);
    let commits: Vec<String> = (merged.assembly.unwrap().merge_bases.into_iter())
        .map(|kept| kept.commit)
        .collect();
    assert_eq!(commits, ["aaaa", "bbbb", "cccc"]);
}

#[test]
fn a_plain_yard_log_and_an_assembly_s_opened_apart_merge_to_the_one_opened_earlier() {
    let assembly = started();
    let plain = YardLog::open("feat/shelf", "develop", at(50), main_agent());
    let merged = merge_root(None, &plain.root, &assembly.root);
    assert_eq!(merged.key, assembly.root.key);
    assert!(merged.assembly.is_some());
    let earlier = YardLog::open("feat/shelf", "develop", at(0).min(at(0)), other_session());
    let later = {
        let mut later = started();
        later.root.opened.at = at(60);
        later
    };
    let merged = merge_root(None, &later.root, &earlier.root);
    assert_eq!(merged.key, earlier.root.key);
    assert!(merged.assembly.is_none());
}

//! Two copies of an Assembly's root merged: one `assembly` section, with every cycle, pause and
//! return either holds, the earlier drop, and the earlier merge, which the forge's corrects.

mod tasks;

use yardlog::merge::merge_root;
use yardlog::record::assembly::{Cycle, Dropped};
use yardlog::record::keys::CycleKey;
use yardlog::record::line::StationId;
use yardlog::write::ship::{pull, seen};
use yardlog::{Act, Actor, Time, YardLog};

use super::endings::{approved, merged_pull};
use super::{facts, started};
use crate::common::{ada, at, main_agent, other_session};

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

/// The merge kept of `one` and `other`, two copies of `base`, whichever of them this copy is: its
/// commit, when it was merged and when it was recorded, in seconds.
fn kept(base: &YardLog, one: &YardLog, other: &YardLog) -> (String, u64, u64) {
    let [here, there] = [(one, other), (other, one)].map(|(ours, theirs)| {
        let joined = merge_root(Some(&base.root), &ours.root, &theirs.root);
        joined.assembly.unwrap().merged.unwrap()
    });
    assert_eq!(here, there, "either copy joins the other alike");
    let seconds = |time: Time| time.unix_seconds() - at(0).unix_seconds();
    (here.commit, seconds(here.at.unwrap()), seconds(here.act.at))
}

/// `base`, in which the merge `commit` that its base branch showed at `merged` was recorded at
/// `recorded`.
fn shown(base: &YardLog, commit: &str, merged: u64, recorded: u64) -> YardLog {
    let mut log = base.clone();
    let merge = (commit.to_owned(), at(merged));
    seen(&mut log, merge, (ada(), at(recorded)), &facts()).unwrap();
    log
}

/// `base`, in which its pull request was recorded at `recorded` as merged with `m1`, at `merged`
/// where the forge gave that.
fn given(base: &YardLog, merged: Option<u64>, recorded: u64) -> YardLog {
    let mut log = base.clone();
    pull(&mut log, &merged_pull(recorded, merged.map(at)), &facts()).unwrap();
    log
}

#[test]
fn a_merge_either_copy_holds_is_kept_the_earlier_recorded_where_both_hold_one() {
    let base = approved();
    let first = shown(&base, "b1", 30, 40);
    assert_eq!(kept(&base, &first, &base), ("b1".to_owned(), 30, 40));
    let second = shown(&base, "b2", 25, 50);
    assert_eq!(kept(&base, &first, &second), ("b1".to_owned(), 30, 40));
}

#[test]
fn the_merge_the_forge_gave_one_copy_is_kept_at_the_earlier_time_whenever_it_was_recorded() {
    let base = approved();
    let seen_alone = shown(&base, "b1", 30, 40);
    for (merged, recorded, expected) in [
        // The base branch's was recorded first.
        (Some(28), 50, (28, 40)),
        (Some(35), 50, (30, 40)),
        (None, 50, (30, 40)),
        // The forge's was.
        (Some(28), 35, (28, 35)),
        (Some(35), 35, (30, 35)),
    ] {
        let forge = given(&base, merged, recorded);
        let expected = ("m1".to_owned(), expected.0, expected.1);
        let joined = kept(&base, &seen_alone, &forge);
        assert_eq!(joined, expected, "{merged:?} at {recorded}");
    }
    // One copy went on to record the forge's in the place of the merge both hold.
    let replaced = given(&seen_alone, Some(28), 50);
    let joined = kept(&seen_alone, &seen_alone, &replaced);
    assert_eq!(joined, ("m1".to_owned(), 28, 40));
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

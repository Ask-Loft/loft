//! The interruption a merge or a drop ends: where every agent of an Assembly at work had gone
//! unheard by its merge, the record of the merge records that interruption too, so that the time
//! until the merge is paused and not at work, and a drop does the same. It starts no earlier than
//! the person's last answer, and an Assembly that waited on the person, or that the person paused,
//! was not interrupted. What agents did after the merge, which may be recorded long after it was
//! made, changes nothing of it.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::Channel;
use yardlog::assembly::figures::{Figures, figures, last_change};
use yardlog::assembly::heard::Silence;
use yardlog::assembly::standing::UNHEARD;
use yardlog::record::assembly::{Cause, Pause};
use yardlog::write::Facts;
use yardlog::write::pause::{Gap, Hold, carried_on, pause};
use yardlog::write::respond::close;
use yardlog::write::ship::{drop, pull, seen};

use super::{approved, merged_pull, tag};
use crate::assembly::{facts, send, write};
use crate::common::{ada, answer, at, context, main_agent, other_session, person};

/// The silences of a session last heard at `last` seconds, silent before then during each of
/// `earlier`.
fn beats(last: u64, earlier: &[(u64, u64)]) -> Vec<Silence> {
    let earlier = (earlier.iter()).map(|&(since, until)| (at(since), Some(at(until))));
    std::iter::once((at(last), None)).chain(earlier).collect()
}

/// The facts of a write where each of `sessions` was heard as it says.
fn hearing(sessions: &[(&str, Vec<Silence>)]) -> Facts {
    let heard = (sessions.iter()).map(|(session, heard)| ((*session).to_owned(), heard.clone()));
    Facts {
        heard: heard.collect(),
        ..facts()
    }
}

/// The facts of a write where the main agent's session was last heard at `last` seconds.
fn heard(last: u64) -> Facts {
    hearing(&[("session-a", beats(last, &[]))])
}

/// Records in `log` its merge at `merged` seconds, seen on the base branch by the person at
/// `seconds`, with `facts`.
fn see_with(log: &mut YardLog, merged: u64, seconds: u64, facts: &Facts) {
    let merge = ("m1".to_owned(), at(merged));
    seen(log, merge, (ada(), at(seconds)), facts).unwrap();
}

/// Records in `log` its merge as [`see_with`] does, the main agent's session last heard at `last`.
fn see(log: &mut YardLog, merged: u64, seconds: u64, last: u64) {
    see_with(log, merged, seconds, &heard(last));
}

/// When each pause of `log` that an interruption caused started, in seconds.
fn interruptions(log: &YardLog) -> Vec<u64> {
    (pauses(log).iter())
        .filter(|pause| pause.cause == Cause::Interruption)
        .map(|pause| pause.since.unwrap().unix_seconds() - at(0).unix_seconds())
        .collect()
}

/// A note `id` at Ship.
fn note(id: &str) -> serde_json::Value {
    json!([{"id": id, "kind": "note", "stage": "ship", "markdown": "More."}])
}

fn pauses(log: &YardLog) -> &[Pause] {
    &log.assembly().unwrap().pauses
}

/// The figures of the last cycle of `log`, read long after the merge.
fn shipping(log: &YardLog) -> Figures<'_> {
    figures(log, at(90_000), None).pop().unwrap()
}

#[test]
fn a_merge_once_every_agent_went_unheard_records_the_interruption_it_ended() {
    let mut log = approved();
    see(&mut log, 500, 600, 20);
    let merged = log.assembly().unwrap().merged.clone().unwrap();
    let [ended] = pauses(&log) else {
        panic!("one pause: {:?}", pauses(&log));
    };
    assert_eq!(ended.cause, Cause::Interruption);
    assert_eq!(ended.since, Some(at(20)));
    assert_eq!(ended.deed.act, merged.act);
    assert_eq!(ended.head.as_deref(), Some("c1"));
    let resumed = ended.resumed.as_ref().expect("the merge ended it");
    assert_eq!(resumed.deed.act, merged.act);
    let ship = shipping(&log);
    assert_eq!((ship.paused, ship.waiting), (500 - 20, 0));
    assert_eq!(ship.at_work, 20 - 12, "from the start of Ship at 12");
    assert_eq!(
        ship.people,
        [],
        "who recorded the merge did not work in the cycle"
    );
}

#[test]
fn a_merge_before_every_agent_went_unheard_for_60_seconds_records_no_interruption() {
    let unheard = |seconds: u64| {
        let mut log = approved();
        see(&mut log, 20 + seconds, 5_000, 20);
        pauses(&log).len()
    };
    assert_eq!(unheard(UNHEARD - 1), 0);
    assert_eq!(unheard(UNHEARD), 1);
}

#[test]
fn a_merge_where_no_agent_was_heard_on_the_machine_records_no_interruption() {
    let mut log = approved();
    let merge = ("m1".to_owned(), at(500));
    seen(&mut log, merge, (ada(), at(600)), &facts()).unwrap();
    assert_eq!(pauses(&log), []);
}

#[test]
fn an_interruption_a_merge_ends_starts_no_earlier_than_the_person_s_last_answer() {
    let mut log = approved();
    send(&mut log, &tag(), 20);
    answer(&mut log, "q", "Yes", &person(Channel::Page, 300));
    see(&mut log, 1_000, 2_000, 25);
    assert_eq!(pauses(&log)[0].since, Some(at(300)));
    let ship = shipping(&log);
    assert_eq!((ship.waiting, ship.paused), (300 - 20, 1_000 - 300));
    assert_eq!(ship.at_work, 20 - 12);
}

#[test]
fn a_merge_while_the_assembly_waits_on_the_person_or_is_paused_records_no_interruption() {
    let mut waiting = approved();
    send(&mut waiting, &tag(), 20);
    see(&mut waiting, 1_000, 2_000, 25);
    assert_eq!(pauses(&waiting), []);
    let ship = shipping(&waiting);
    assert_eq!((ship.at_work, ship.waiting), (20 - 12, 1_000 - 20));
    let mut paused = approved();
    let lunch = Hold {
        at: at(30),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Page,
        recorder: None,
        reason: None,
    };
    pause(&mut paused, &lunch, &facts(), false).unwrap();
    see(&mut paused, 1_000, 2_000, 25);
    let causes: Vec<Cause> = pauses(&paused).iter().map(|pause| pause.cause).collect();
    assert_eq!(causes, [Cause::Person]);
}

#[test]
fn a_fast_forward_dated_by_the_last_change_ends_no_interruption() {
    let mut log = approved();
    send(&mut log, &tag(), 20);
    answer(&mut log, "q", "Yes", &person(Channel::Page, 300));
    let last = last_change(&log);
    assert_eq!(last, at(300));
    see(&mut log, 300, 2_000, 25);
    assert_eq!(pauses(&log), []);
}

#[test]
fn a_merge_after_the_agent_closed_yard_log_ends_the_interruption_since_the_close() {
    let mut log = approved();
    close(&mut log, main_agent(), at(40)).unwrap();
    see(&mut log, 1_000, 2_000, 25);
    assert_eq!(pauses(&log)[0].since, Some(at(40)));
    assert_eq!(shipping(&log).at_work, 40 - 12);
}

#[test]
fn a_merge_after_a_close_ends_the_interruption_since_every_agent_first_went_unheard_from_then_on() {
    let since = |merged: u64, heard: &Facts| {
        let mut log = approved();
        write(&mut log, &note("n"), &context(&other_session(), 30));
        close(&mut log, main_agent(), at(40)).unwrap();
        see_with(&mut log, merged, 2_000, heard);
        interruptions(&log).first().copied()
    };
    // The session that closed it was heard until 70, and again from 500 until the merge.
    let returned = beats(1_100, &[(70, 500)]);
    let alone = hearing(&[("session-a", returned.clone())]);
    assert_eq!(since(1_000, &alone), Some(70));
    // While another session was still heard, not every agent had gone unheard.
    let another = |last, silences: &[_]| {
        let sessions = [
            ("session-a", returned.clone()),
            ("session-b", beats(last, silences)),
        ];
        hearing(&sessions)
    };
    assert_eq!(since(1_000, &another(200, &[])), Some(200));
    assert_eq!(since(1_000, &another(1_100, &[(200, 700)])), Some(200));
    // Sixty seconds lie between 440 and the first session's return, and no less counts.
    let silent_from = |start| another(1_100, &[(start, 700)]);
    assert_eq!(since(1_000, &silent_from(500 - UNHEARD)), Some(440));
    assert_eq!(since(1_000, &silent_from(501 - UNHEARD)), None);
    // Nor does a silence that the merge cut shorter than that.
    assert_eq!(since(70 + UNHEARD, &alone), Some(70));
    assert_eq!(since(69 + UNHEARD, &alone), None);
}

#[test]
fn a_drop_once_every_agent_went_unheard_records_the_interruption_it_ended() {
    let recorded = |closed_at: Option<u64>| {
        let mut log = approved();
        if let Some(closed_at) = closed_at {
            close(&mut log, main_agent(), at(closed_at)).unwrap();
        }
        let by = (other_session(), at(1_000));
        drop(&mut log, "Not needed.", by, &heard(25)).unwrap();
        let act = log.assembly().unwrap().dropped.clone().unwrap().act;
        let [ended] = pauses(&log) else {
            panic!("one pause: {:?}", pauses(&log));
        };
        assert_eq!(ended.cause, Cause::Interruption);
        assert_eq!(ended.resumed.as_ref().unwrap().deed.act, act);
        let ship = shipping(&log);
        (interruptions(&log), ship.at_work, ship.paused)
    };
    // From when its agent was last heard, or from the close that came after it.
    assert_eq!(recorded(None), (vec![25], 25 - 12, 1_000 - 25));
    assert_eq!(recorded(Some(40)), (vec![40], 40 - 12, 1_000 - 40));
}

#[test]
fn a_drop_before_every_agent_went_unheard_for_60_seconds_records_no_interruption() {
    for closed in [false, true] {
        let dropped = |seconds: u64| {
            let mut log = approved();
            if closed {
                close(&mut log, main_agent(), at(20)).unwrap();
            }
            let by = (main_agent(), at(20 + seconds));
            drop(&mut log, "Not needed.", by, &heard(20)).unwrap();
            pauses(&log).len()
        };
        assert_eq!(dropped(UNHEARD - 1), 0, "closed: {closed}");
        assert_eq!(dropped(UNHEARD), 1, "closed: {closed}");
    }
}

#[test]
fn a_drop_after_an_agent_carried_on_records_no_second_interruption() {
    let mut log = approved();
    let gap = Gap {
        since: at(20),
        at: at(700),
        agent: main_agent(),
    };
    carried_on(&mut log, &gap, &facts()).unwrap();
    drop(&mut log, "Not needed.", (main_agent(), at(700)), &heard(20)).unwrap();
    assert_eq!(interruptions(&log), [20]);
}

#[test]
fn an_agent_heard_again_only_after_the_merge_had_gone_unheard_by_it() {
    let mut log = approved();
    let returned = hearing(&[("session-a", beats(950, &[(5, 100), (120, 900)]))]);
    see_with(&mut log, 500, 1_000, &returned);
    assert_eq!(interruptions(&log), [120]);
    let ship = shipping(&log);
    assert_eq!((ship.at_work, ship.paused), (120 - 12, 500 - 120));
    // Heard again just before the merge, it had not.
    for merged in [900, 940] {
        let mut heard = approved();
        see_with(&mut heard, merged, 1_000, &returned);
        assert_eq!(pauses(&heard), []);
    }
}

#[test]
fn what_an_agent_wrote_after_the_merge_does_not_shorten_the_interruption_the_merge_ended() {
    let returned = beats(890, &[(20, 700)]);
    let newcomer = beats(890, &[]);
    let heard = hearing(&[("session-a", returned), ("session-b", newcomer)]);
    let merge = merged_pull(900, Some(at(500)));
    for write_after in [
        // The session that worked on it writes again.
        (|log| {
            write(log, &note("n"), &context(&main_agent(), 800));
        }) as fn(&mut YardLog),
        // A session that never worked on it before writes.
        |log| {
            write(log, &note("n"), &context(&other_session(), 800));
        },
        // An agent asks the person, who has not answered or who answered since.
        |log| send(log, &tag(), 800),
        |log| {
            send(log, &tag(), 800);
            answer(log, "q", "Yes", &person(Channel::Page, 850));
        },
        // The agent closes Yard Log.
        |log| {
            let _ = close(log, main_agent(), at(800));
        },
    ] {
        let mut log = approved();
        write_after(&mut log);
        if log.is_closed() {
            see_with(&mut log, 500, 900, &heard);
        } else {
            pull(&mut log, &merge, &heard).unwrap();
        }
        assert_eq!(interruptions(&log), [20]);
        assert_eq!(shipping(&log).at_work, 20 - 12);
    }
}

#[test]
fn a_merge_during_an_interruption_an_agent_recorded_since_records_no_second_one() {
    let mut log = approved();
    let gap = Gap {
        since: at(20),
        at: at(700),
        agent: main_agent(),
    };
    carried_on(&mut log, &gap, &facts()).unwrap();
    let heard = hearing(&[("session-a", beats(890, &[(20, 700)]))]);
    pull(&mut log, &merged_pull(900, Some(at(500))), &heard).unwrap();
    assert_eq!(interruptions(&log), [20]);
    let ship = shipping(&log);
    assert_eq!((ship.at_work, ship.paused), (20 - 12, 500 - 20));
}

#[test]
fn a_pull_request_recorded_as_merged_records_the_interruption_its_merge_ended_and_only_once() {
    let mut log = approved();
    pull(&mut log, &merged_pull(600, Some(at(500))), &heard(20)).unwrap();
    assert_eq!(pauses(&log)[0].since, Some(at(20)));
    assert_eq!(shipping(&log).at_work, 20 - 12);
    let mut replaced = approved();
    see(&mut replaced, 500, 600, 20);
    let replacing = merged_pull(700, Some(at(450)));
    pull(&mut replaced, &replacing, &heard(20)).unwrap();
    assert_eq!(pauses(&replaced).len(), 1);
    assert_eq!(shipping(&replaced).paused, 450 - 20);
}

#[test]
fn a_branch_merged_by_hand_and_pushed_hours_later_counts_none_of_those_hours_as_work() {
    let mut log = approved();
    let last = last_change(&log);
    see(&mut log, 12, 40_000, 20);
    assert_eq!(last, at(12), "a fast-forward is dated by the last change");
    let pushed = merged_pull(50_100, Some(at(50_000)));
    pull(&mut log, &pushed, &heard(20)).unwrap();
    let ship = shipping(&log);
    assert_eq!((ship.at_work, ship.paused, ship.waiting), (0, 0, 0));
}

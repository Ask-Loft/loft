//! Pausing and resuming an Assembly: the person's pause keeps it at its station and cycle until
//! the person resumes it, a pause or a resume of an Assembly that has ended is refused, and an
//! Assembly at work whose agents all went unheard reads as paused by an interruption, which the
//! first agent heard on it again records.

use serde_json::json;
use yardlog::YardLog;
use yardlog::actor::act::{Actor, Channel};
use yardlog::assembly::standing::{State, UNHEARD, standing};
use yardlog::guards::{Action, Facts, File, Rule, judge};
use yardlog::modes::Mode;
use yardlog::record::assembly::{Cause, Deed, Dropped};
use yardlog::strictness::{Level, Response};
use yardlog::write::pause::{Gap, Hold, Unheld, carried_on, pause, resume};
use yardlog::write::respond::close;

use super::{facts, send, started};
use crate::common::{
    answer, at, context, main_agent, other_session, person, question, subagent, write,
};

/// The person's pause or resume at `seconds`, asked in the chat and recorded by the main agent.
fn asked(seconds: u64, reason: Option<&str>) -> Hold {
    Hold {
        at: at(seconds),
        person: ("Ada".to_owned(), "ada@example.com".to_owned()),
        channel: Channel::Terminal,
        recorder: Some(main_agent()),
        reason: reason.map(str::to_owned),
    }
}

/// The question `which` of Intent.
fn which() -> serde_json::Value {
    let mut asked = question("which");
    asked["stage"] = json!("order");
    json!([asked])
}

fn state(log: &YardLog) -> State {
    standing(log, false).unwrap().state
}

#[test]
fn a_pause_keeps_the_station_and_the_cycle_and_reads_the_assembly_as_paused() {
    let mut log = started();
    let cycle = log.assembly().unwrap().current().unwrap().key;
    let (key, revision) =
        pause(&mut log, &asked(10, Some("Lunch first.")), &facts(), false).unwrap();
    assert_eq!(revision, log.root.revision);
    let assembly = log.assembly().unwrap();
    let held = assembly.pauses.iter().find(|each| each.key == key).unwrap();
    assert_eq!(held.cause, Cause::Person);
    assert_eq!(
        held.deed.act.actor,
        Actor::Person {
            name: "Ada".to_owned(),
            email: "ada@example.com".to_owned(),
        }
    );
    assert_eq!(held.deed.act.at, at(10));
    assert_eq!(held.deed.channel, Some(Channel::Terminal));
    assert_eq!(held.deed.recorder, Some(main_agent()));
    assert_eq!(held.reason.as_deref(), Some("Lunch first."));
    assert_eq!(held.head.as_deref(), Some("c1"));
    assert_eq!(held.resumed, None);
    let current = assembly.current().unwrap();
    assert_eq!((current.key, current.station.as_str()), (cycle, "order"));
    assert_eq!(current.end, None);
    assert_eq!(state(&log), State::Paused);
}

#[test]
fn a_resume_lifts_the_person_s_pause_and_records_who_resumed_it_where_and_on_which_model() {
    let mut log = started();
    let (key, _) = pause(&mut log, &asked(10, None), &facts(), false).unwrap();
    let again = pause(&mut log, &asked(11, None), &facts(), false);
    assert_eq!(again, Err(Unheld::Paused));
    let (resumed, _) = resume(&mut log, &asked(20, None), &facts(), false).unwrap();
    assert_eq!(resumed, key);
    let lifted = log.assembly().unwrap().pauses[0].resumed.clone().unwrap();
    assert_eq!(lifted.deed.act.at, at(20));
    assert_eq!(lifted.deed.channel, Some(Channel::Terminal));
    assert_eq!(lifted.deed.recorder, Some(main_agent()));
    assert_eq!(lifted.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(state(&log), State::AtWork);
}

#[test]
fn a_resume_of_an_assembly_the_person_did_not_pause_is_refused_and_records_nothing() {
    let mut log = started();
    let before = log.clone();
    assert_eq!(
        resume(&mut log, &asked(20, None), &facts(), false),
        Err(Unheld::NotPaused)
    );
    assert_eq!(log, before);
}

#[test]
fn a_pause_or_a_resume_of_an_assembly_that_shipped_or_was_dropped_is_refused_and_records_nothing() {
    let shipped = started();
    let mut dropped = started();
    dropped.root.assembly.as_deref_mut().unwrap().dropped = Some(Dropped {
        act: yardlog::Act {
            at: at(5),
            revision: 2,
            actor: Actor::Agent(main_agent()),
        },
        reason: "Not needed.".to_owned(),
        head: None,
    });
    for (log, on_base, ended) in [
        (shipped, true, State::Shipped),
        (dropped, false, State::Dropped),
    ] {
        for act in [pause, resume] {
            let mut log = log.clone();
            let before = log.clone();
            let refused = act(&mut log, &asked(10, None), &facts(), on_base).unwrap_err();
            assert_eq!(refused, Unheld::Ended(ended));
            assert!(refused.to_string().contains(ended.as_str()), "{refused}");
            assert_eq!(log, before);
        }
    }
}

#[test]
fn the_submissions_open_at_a_pause_stay_open_and_the_person_answers_them_while_it_lasts() {
    let mut log = started();
    send(&mut log, &which(), 5);
    pause(&mut log, &asked(10, None), &facts(), false).unwrap();
    let open = yardlog::query::open_submissions(&log);
    assert_eq!(open.len(), 1);
    assert_eq!(
        state(&log),
        State::Paused,
        "a pause reads whatever it waits on"
    );
    answer(&mut log, "which", "A", &person(Channel::Page, 12));
    assert_eq!(state(&log), State::Paused);
    assert_eq!(yardlog::query::open_submissions(&log).len(), 0);
}

#[test]
fn the_agents_of_an_assembly_are_the_sessions_whose_acts_it_holds_a_subagent_through_its_session() {
    let mut log = started();
    let task = json!([{"id": "t1", "kind": "task", "stage": "order", "title": "Look"}]);
    write(&mut log, &task, &context(&subagent(), 5));
    let note = json!([{"id": "n1", "kind": "note", "stage": "order", "title": "Seen", "markdown": "Seen."}]);
    write(&mut log, &note, &context(&other_session(), 6));
    let found: Vec<&str> = (standing(&log, false).unwrap().sessions.iter())
        .map(|agent| agent.session.as_str())
        .collect();
    assert_eq!(found, ["session-a", "session-b"]);
}

#[test]
fn an_assembly_at_work_whose_agents_all_went_unheard_reads_as_paused_by_an_interruption_since_the_last_was_heard()
 {
    let log = started();
    let now = at(1_000);
    let heard = |seconds: u64| Some(at(seconds));
    let at_work = standing(&log, false).unwrap();
    let quiet = at_work
        .clone()
        .heard(&[heard(100), heard(1_000 - UNHEARD)], now);
    assert_eq!(quiet.state, State::Paused);
    assert_eq!(quiet.interrupted, Some(at(1_000 - UNHEARD)));
    let one_heard = at_work
        .clone()
        .heard(&[heard(100), heard(1_000 - UNHEARD + 1)], now);
    assert_eq!(
        (one_heard.state, one_heard.interrupted),
        (State::AtWork, None)
    );
    let never_heard = at_work.heard(&[None], now);
    assert_eq!(
        (never_heard.state, never_heard.interrupted),
        (State::AtWork, None)
    );
}

#[test]
fn an_interruption_starts_at_the_person_s_last_answer_where_that_came_after_the_agents_were_heard()
{
    let mut log = started();
    send(&mut log, &which(), 5);
    answer(&mut log, "which", "A", &person(Channel::Page, 300));
    let by = |heard: u64, now: u64| {
        let read = standing(&log, false).unwrap();
        read.heard(&[Some(at(heard))], at(now)).interrupted
    };
    assert_eq!(by(10, 1_000), Some(at(300)));
    assert_eq!(by(400, 1_000), Some(at(400)));
    // The agents had gone unheard before the answer, and it does not make them heard.
    assert_eq!(by(10, 310), Some(at(300)));
}

#[test]
fn an_assembly_that_waits_on_the_person_or_that_the_person_paused_is_not_read_as_interrupted() {
    let mut log = started();
    send(&mut log, &which(), 5);
    let now = at(1_000);
    let waiting = standing(&log, false).unwrap().heard(&[Some(at(10))], now);
    assert_eq!(
        (waiting.state, waiting.interrupted),
        (State::WaitsOnYou, None)
    );
    pause(&mut log, &asked(10, None), &facts(), false).unwrap();
    let paused = standing(&log, false).unwrap().heard(&[Some(at(10))], now);
    assert_eq!((paused.state, paused.interrupted), (State::Paused, None));
}

#[test]
fn an_agent_heard_again_records_the_pause_by_an_interruption_with_its_start_its_end_and_its_session()
 {
    let mut log = started();
    let gap = Gap {
        since: at(100),
        at: at(500),
        agent: other_session(),
    };
    let key = carried_on(&mut log, &gap, &facts()).unwrap();
    let assembly = log.assembly().unwrap();
    let recorded = assembly.pauses.iter().find(|each| each.key == key).unwrap();
    assert_eq!(recorded.cause, Cause::Interruption);
    assert_eq!(recorded.since, Some(at(100)));
    let resumed = recorded.resumed.as_ref().unwrap();
    let by = |deed: &Deed| (deed.act.at, deed.act.actor.clone());
    let session = Actor::Agent(other_session());
    assert_eq!(by(&resumed.deed), (at(500), session.clone()));
    assert_eq!(by(&recorded.deed), (at(500), session));
    assert_eq!(state(&log), State::AtWork);
}

#[test]
fn an_agent_heard_again_once_yard_log_is_closed_records_nothing() {
    let mut log = started();
    close(&mut log, main_agent(), at(200)).unwrap();
    let before = log.clone();
    let gap = Gap {
        since: at(200),
        at: at(500),
        agent: main_agent(),
    };
    assert_eq!(carried_on(&mut log, &gap, &facts()), None);
    assert_eq!(log, before);
}

#[test]
fn an_interruption_recorded_or_a_change_an_agent_made_since_the_last_beat_starts_the_next_one_later()
 {
    let mut log = started();
    let gap = Gap {
        since: at(100),
        at: at(500),
        agent: main_agent(),
    };
    carried_on(&mut log, &gap, &facts()).unwrap();
    let beat = [Some(at(100))];
    let soon = standing(&log, false)
        .unwrap()
        .heard(&beat, at(500 + UNHEARD - 1));
    assert_eq!((soon.state, soon.interrupted), (State::AtWork, None));
    let later = standing(&log, false)
        .unwrap()
        .heard(&beat, at(500 + UNHEARD));
    assert_eq!(
        (later.state, later.interrupted),
        (State::Paused, Some(at(500)))
    );
}

/// The actions a tool call of an agent may start: an edit of code, a commit, and any other call.
fn calls() -> [Action; 3] {
    [
        Action::Edit(vec![File::relative("src/shelf.rs")]),
        Action::Commit {
            files: vec![File::relative("src/shelf.rs")],
            left_behind: Vec::new(),
            ignored: Vec::new(),
        },
        Action::ToolCall,
    ]
}

fn judged(log: &YardLog, action: &Action) -> Option<yardlog::guards::Breach> {
    let facts = Facts {
        assembly: log.assembly(),
        ..Facts::default()
    };
    judge(Mode::Build, action, facts)
}

#[test]
fn each_tool_call_of_a_paused_assembly_is_refused_at_every_level_saying_why_and_how_it_resumes() {
    let mut log = started();
    pause(&mut log, &asked(10, Some("Lunch first.")), &facts(), false).unwrap();
    for action in calls() {
        let breach = judged(&log, &action).unwrap();
        assert_eq!(breach.rule, Rule::AssemblyPaused);
        let message = breach.message();
        assert!(message.contains("assembly-paused"), "{message}");
        assert!(message.contains("Lunch first."), "{message}");
        assert!(message.contains("loft yard assembly resume"), "{message}");
        for level in [Level::Enforce, Level::Warn, Level::Record] {
            assert_eq!(level.respond(&breach), Response::Refuse);
        }
    }
}

#[test]
fn a_turn_s_end_and_every_call_once_resumed_or_never_paused_break_no_pause() {
    let mut log = started();
    assert_eq!(judged(&log, &Action::ToolCall), None);
    pause(&mut log, &asked(10, None), &facts(), false).unwrap();
    let end = Action::TurnEnd { kept_going: false };
    assert_ne!(
        judged(&log, &end).map(|breach| breach.rule),
        Some(Rule::AssemblyPaused)
    );
    resume(&mut log, &asked(20, None), &facts(), false).unwrap();
    for action in calls() {
        let rule = judged(&log, &action).map(|breach| breach.rule);
        assert_ne!(rule, Some(Rule::AssemblyPaused));
    }
}

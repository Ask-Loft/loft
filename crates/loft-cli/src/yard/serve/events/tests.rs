use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::arrival::{Finding, Lasts, LogAt, kept_at};
use super::{ByLog, Event, Who, arrivals};

fn event(session: &str, dir: &str) -> Event {
    let posted = json!({
        "session": session, "dir": dir, "at": "2026-10-22T09:30:00Z", "kind": "turn.start"
    });
    Event::read(&posted).unwrap()
}

#[test]
fn a_batch_finds_each_agent_s_working_tree_once_and_opens_the_yard_log_there() {
    let events: Vec<Event> = (0..100)
        .map(|n| event(if n % 2 == 0 { "s1" } else { "s2" }, "/work/a"))
        .collect();
    let mut asked = Vec::new();
    let mut opened = Vec::new();
    let finding = Finding {
        working: |event: &Event| {
            asked.push(event.session.clone());
            if event.session == "s1" {
                "/work/b"
            } else {
                "/work/a"
            }
            .to_owned()
        },
        open: |dir: &str| {
            opened.push(dir.to_owned());
            None
        },
        open_on: |_: &LogAt| None,
        lasts: Lasts::new(),
    };
    arrivals(&events, finding);
    asked.sort();
    assert_eq!(asked, ["s1", "s2"]);
    opened.sort();
    assert_eq!(opened, ["/work/a", "/work/b"]);
}

#[test]
fn a_batch_opens_the_yard_log_of_each_directory_it_names_once() {
    let events: Vec<Event> = (0..1000)
        .map(|n| event("s1", if n % 2 == 0 { "/work/a" } else { "/work/b" }))
        .collect();
    let mut opened = Vec::new();
    let finding = Finding {
        working: |event: &Event| event.dir.clone(),
        open: |dir: &str| {
            opened.push(dir.to_owned());
            None
        },
        open_on: |_: &LogAt| None,
        lasts: Lasts::new(),
    };
    let found = arrivals(&events, finding);
    assert_eq!(found.len(), 1000);
    opened.sort();
    assert_eq!(opened, ["/work/a", "/work/b"]);
}

/// The Yard Log of branch `feat` in the worktree `/work/a`.
fn work() -> LogAt {
    ("/work/a".to_owned(), "feat".to_owned())
}

/// An event of session `s1`'s agent `agent`, the main agent where it names none, in `dir`.
fn of(dir: &str, agent: Option<&str>) -> Event {
    let mut posted = json!({
        "session": "s1", "dir": dir, "at": "2026-10-22T09:30:00Z", "kind": "request"
    });
    if let Some(id) = agent {
        posted["agent"] = json!({ "id": id, "type": "Explore" });
    }
    Event::read(&posted).unwrap()
}

/// Where each of `events` is kept, `/work/a`'s directory holding the open Yard Log [`work`] and
/// every other none, with `lasts` as the batch arrives and `open` saying which Yard Logs are open.
fn placed(events: &[Event], lasts: Lasts, open: bool) -> Vec<Option<LogAt>> {
    let own = |index: usize| (events[index].dir == "/work/a").then(work);
    kept_at(events, own, |_| open, lasts)
}

/// Session `s1`'s agent `who` last kept in [`work`].
fn last_of(who: Who) -> Lasts {
    let key = of("/work/a", None).session_key();
    Lasts::from([((key, who), work())])
}

#[test]
fn an_event_where_no_yard_log_is_open_is_kept_where_its_agent_s_last_event_was() {
    let found = placed(&[of("/elsewhere", None)], last_of(Who::Main), true);
    assert_eq!(found, [Some(work())]);
}

#[test]
fn a_subagent_none_of_whose_events_was_kept_is_kept_where_its_main_agent_s_last_event_was() {
    let found = placed(&[of("/its-own", Some("a1"))], last_of(Who::Main), true);
    assert_eq!(found, [Some(work())]);
}

#[test]
fn a_subagent_whose_last_yard_log_is_closed_is_kept_where_its_main_agent_s_last_event_was() {
    let closed: LogAt = ("/its-own".to_owned(), "closed".to_owned());
    let event = of("/its-own", Some("a1"));
    let mut lasts = last_of(Who::Main);
    lasts.insert((event.session_key(), event.who.clone()), closed.clone());
    let found = kept_at(&[event], |_| None, |at| *at != closed, lasts);
    assert_eq!(found, [Some(work())]);
}

#[test]
fn an_event_is_kept_where_an_earlier_event_of_its_batch_left_its_agent() {
    let events = [
        of("/elsewhere", None),
        of("/work/a", None),
        of("/elsewhere", None),
    ];
    let found = placed(&events, Lasts::new(), true);
    assert_eq!(found, [None, Some(work()), Some(work())]);
}

#[test]
fn an_event_is_not_kept_where_its_agent_s_last_event_was_once_that_yard_log_is_closed() {
    let found = placed(&[of("/elsewhere", None)], last_of(Who::Main), false);
    assert_eq!(found, [None]);
}

#[test]
fn an_event_of_another_session_is_not_kept_where_this_session_s_last_event_was() {
    let other: Value = json!({
        "session": "s2", "dir": "/elsewhere", "at": "2026-10-22T09:30:00Z", "kind": "request"
    });
    let found = placed(&[Event::read(&other).unwrap()], last_of(Who::Main), true);
    assert_eq!(found, [None]);
}

fn value_size<K, V>(_: &BTreeMap<K, V>) -> usize {
    size_of::<V>()
}

#[test]
fn a_log_s_slot_in_a_session_s_map_stays_pointer_sized() {
    assert!(value_size(&ByLog::new()) <= size_of::<usize>());
}

use std::collections::{BTreeMap, HashMap};

use serde_json::{Value, json};

use super::arrival::{Finding, Lasts, Launchers, LogAt, kept_at};
use super::{ByLog, Event, SESSIONS_KEPT, Who, arrivals, hold, loaded};
use yardlog_store::home::Home;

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
        launchers: Launchers::new(),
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
        launchers: Launchers::new(),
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
    kept_at(events, own, |_| open, (lasts, &Launchers::new()))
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
    let found = kept_at(
        &[event],
        |_| None,
        |at| *at != closed,
        (lasts, &Launchers::new()),
    );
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

#[test]
fn a_delegate_s_event_that_no_yard_log_of_its_own_keeps_goes_where_a_launcher_s_last_event_was() {
    let sub = Who::Sub {
        id: "a1".to_owned(),
        kind: "Plan".to_owned(),
    };
    let event = of("/its-own", None);
    let own: LogAt = ("/its-own".to_owned(), "own".to_owned());
    let up = |who: &Who| {
        let chain = vec![
            ("near".to_owned(), who.clone()),
            ("far".to_owned(), Who::Main),
        ];
        Launchers::from([(event.session_key(), chain)])
    };
    let last = |session: &str, who: &Who| ((session.to_owned(), who.clone()), work());
    let at = |lasts: Lasts, launchers: &Launchers, closed: &LogAt| {
        let open = |at: &LogAt| at != closed;
        kept_at(
            std::slice::from_ref(&event),
            |_| None,
            open,
            (lasts, launchers),
        )
        .remove(0)
    };
    let near = Lasts::from([last("near", &sub)]);
    assert_eq!(at(near.clone(), &up(&sub), &own), Some(work()));
    // A subagent's main agent, and a launcher's own launcher, come after it.
    let main = Lasts::from([last("near", &Who::Main)]);
    assert_eq!(at(main, &up(&sub), &own), Some(work()));
    let far = Lasts::from([last("far", &Who::Main)]);
    assert_eq!(at(far, &up(&sub), &own), Some(work()));
    assert_eq!(at(near.clone(), &Launchers::new(), &own), None);
    // Its own last Yard Log comes first while that is open.
    let mut both = near;
    both.insert((event.session_key(), Who::Main), own.clone());
    let elsewhere: LogAt = ("/other".to_owned(), "x".to_owned());
    assert_eq!(at(both.clone(), &up(&sub), &elsewhere), Some(own.clone()));
    assert_eq!(at(both, &up(&sub), &own), Some(work()));
}

fn value_size<K, V>(_: &BTreeMap<K, V>) -> usize {
    size_of::<V>()
}

#[test]
fn a_log_s_slot_in_a_session_s_map_stays_pointer_sized() {
    assert!(value_size(&ByLog::new()) <= size_of::<usize>());
}

/// A request of `session`, in a tree with no Yard Log.
fn early_request(session: &str) -> Event {
    let posted = json!({
        "session": session, "dir": "/work/a", "at": "2026-10-22T09:30:00Z", "kind": "request",
        "model": "opus",
        "tokens": { "input": 50, "cacheRead": 1, "cacheWrite": 1, "output": 1 }
    });
    Event::read(&posted).unwrap()
}

/// A Yard home that is not there, so that no session has an event log.
fn no_home() -> Home {
    Home::at(std::env::temp_dir().join(format!("loft-held-{}", uuid::Uuid::new_v4())))
}

#[test]
fn a_session_whose_requests_no_yard_log_kept_yet_stays_however_many_others_are_heard_of() {
    let home = no_home();
    let mut kept = HashMap::new();
    // More than it keeps, so that it cannot make room by letting go of one of them.
    let holding = SESSIONS_KEPT + 10;
    for session in 0..holding {
        hold(&home, &mut kept, &early_request(&format!("s{session}")));
    }
    for other in 0..4 * SESSIONS_KEPT {
        loaded(&mut kept, &home, &format!("other-{other}"));
    }
    assert_eq!(kept.len(), holding + SESSIONS_KEPT);
    for session in 0..holding {
        let session = format!("s{session}");
        let held = &mut loaded(&mut kept, &home, &session).held;
        let line = held.line(&early_request(&session));
        let spent = &line.unwrap_or_else(|| panic!("{session} lost its request"))["before"];
        assert_eq!(spent[0]["input"], 50, "{session}: {spent}");
    }
    // What holds nothing is let go, down to as many as it keeps.
    loaded(&mut kept, &home, "last");
    assert_eq!(kept.len(), SESSIONS_KEPT);
}

#[test]
fn sessions_that_hold_requests_push_no_other_out_of_memory() {
    let home = no_home();
    let mut kept = HashMap::new();
    for session in 0..2 * SESSIONS_KEPT {
        hold(&home, &mut kept, &early_request(&format!("s{session}")));
    }
    for session in 0..SESSIONS_KEPT {
        loaded(&mut kept, &home, &format!("at-work-{session}"));
    }
    for session in 0..SESSIONS_KEPT {
        let session = format!("at-work-{session}");
        assert!(kept.contains_key(&session), "{session} was let go");
    }
}

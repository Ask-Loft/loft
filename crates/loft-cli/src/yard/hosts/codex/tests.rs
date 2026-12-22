//! How the adapter records the hooks of a session whose agents' turns interleave.

use serde_json::{Value, json};

use super::{Hook, Recorded, observed, record, translator};
use crate::yard::hosts::codex::notification_state::{Progress, Resolution};
use crate::yard::hosts::codex::state::State;

/// The Codex hook `name` of session `s` in turn `turn`, by the subagent `child` where it is
/// named.
fn native(name: &str, turn: Option<&str>, child: bool) -> Hook {
    let mut input = json!({"session_id":"s","cwd":std::env::temp_dir(),"hook_event_name":name});
    if let Some(turn) = turn {
        input["turn_id"] = json!(turn);
    }
    if child {
        input["agent_id"] = json!("child");
        input["agent_type"] = json!("reviewer");
    }
    Hook::read(input).unwrap()
}

/// Records `hook` in `state`, with `meanwhile` heard between its two steps.
fn handled(hook: &Hook, state: &mut State, meanwhile: Option<&Hook>) -> Recorded {
    let observation = observed::observation(hook).unwrap();
    let held = || (Vec::new(), Vec::new());
    let prepared = translator::prepare(&observation, &state.activity, &held);
    if let Some(other) = meanwhile {
        let moment = observed::observation(other).unwrap().moment;
        state.activity.track(other.scene(), &moment);
    }
    record(hook, prepared, state).unwrap()
}

/// A session whose main agent's turn `t` waits on a decision while its subagent runs.
fn waiting() -> State {
    let mut state = State::default();
    handled(
        &native("UserPromptSubmit", Some("t"), false),
        &mut state,
        None,
    );
    handled(&native("SubagentStart", Some("c"), true), &mut state, None);
    let resolution = Resolution {
        log: "log".into(),
        submission: "submission".into(),
        revision: 2,
        tree: "/work".into(),
        branch: "feat/shelf".into(),
        thread: "s".into(),
    };
    assert!(state.notifications.offer(resolution, None).is_some());
    state
}

#[test]
fn a_main_interruption_disarms_even_after_the_observer_drains_the_turn() {
    let mut state = waiting();
    // The socket observer settled the completed turn before the native hook took the lock.
    assert!(state.usage.active.remove("s").is_some());
    let interrupt = native("Interrupt", Some("t"), false);
    let recorded = handled(&interrupt, &mut state, None);
    assert!(!state.notifications.callers["s"].armed);
    assert!(
        state
            .notifications
            .deliveries
            .values()
            .all(|t| t.progress == Progress::Canceled)
    );
    // The subagent still runs, so whose the interruption was stays uncertain to the tasks.
    assert!(recorded.caller.is_none());
    assert!(state.ended_tasks.is_empty());
    let prompt = native("UserPromptSubmit", Some("t2"), false);
    handled(&prompt, &mut state, None);
    assert!(
        state.notifications.callers["s"].armed,
        "a fresh turn rearms"
    );
}

#[test]
fn an_interruption_of_a_turn_a_notification_started_disarms_after_the_observer_drains_it() {
    let mut state = waiting();
    let marker = state
        .notifications
        .deliveries
        .keys()
        .next()
        .unwrap()
        .clone();
    let prompt = json!({"session_id":"s","cwd":std::env::temp_dir(),
        "hook_event_name":"UserPromptSubmit","turn_id":"t3","prompt":format!("{marker}\nGo on")});
    handled(&Hook::read(prompt).unwrap(), &mut state, None);
    assert_eq!(
        state.notifications.deliveries[&marker].progress,
        Progress::Accepted
    );
    state.usage.active.remove("s");
    handled(&native("Interrupt", Some("t3"), false), &mut state, None);
    assert!(!state.notifications.callers["s"].armed);
}

#[test]
fn a_late_interruption_of_an_earlier_turn_leaves_the_newer_turn_armed() {
    for drained in [false, true] {
        let mut state = waiting();
        let prompt = native("UserPromptSubmit", Some("t2"), false);
        handled(&prompt, &mut state, None);
        if drained {
            state.usage.active.remove("s");
        }
        handled(&native("Interrupt", Some("t"), false), &mut state, None);
        assert!(state.notifications.callers["s"].armed, "{drained}");
        let tickets = state.notifications.deliveries.values();
        assert!(
            tickets.into_iter().all(|t| t.progress == Progress::Queued),
            "{drained}"
        );
    }
}

#[test]
fn a_session_kept_before_its_watcher_knew_the_turn_disarms_by_its_accounting() {
    let mut kept = serde_json::to_value(waiting()).unwrap();
    let watcher = kept["notifications"]["callers"]["s"]
        .as_object_mut()
        .unwrap();
    watcher.remove("turn");
    let mut state: State = serde_json::from_value(kept).unwrap();
    handled(&native("Interrupt", Some("t"), false), &mut state, None);
    assert!(!state.notifications.callers["s"].armed);
}

#[test]
fn interrupt_of_the_active_main_turn_disarms_continuation_as_the_last_child_ends() {
    let mut state = waiting();
    assert!(state.notifications.callers["s"].armed);
    assert_eq!(state.usage.active["s"].turn, "t");
    let before = state.events.len();
    let end = native("SubagentStop", Some("c"), true);
    let recorded = handled(
        &native("Interrupt", Some("t"), false),
        &mut state,
        Some(&end),
    );
    assert!(!state.notifications.callers["s"].armed);
    let tickets = state.notifications.deliveries.values();
    assert!(
        tickets
            .into_iter()
            .all(|ticket| ticket.progress == Progress::Canceled)
    );
    assert!(
        state.usage.active["s"].ended,
        "its turn's accounting closes"
    );
    // Whose the interruption was is still uncertain to everything but the turn's own state.
    assert!(recorded.caller.is_none(), "its tasks stay active");
    assert!(state.ended_tasks.is_empty());
    let after: Vec<&Value> = state.events[before..].iter().map(|e| &e["kind"]).collect();
    assert_eq!(
        after,
        [&json!("request")],
        "a gap in its accounting, and no turn's end"
    );
    handled(
        &native("UserPromptSubmit", Some("t2"), false),
        &mut state,
        None,
    );
    assert!(
        state.notifications.callers["s"].armed,
        "a fresh turn rearms"
    );
}

#[test]
fn an_interruption_no_turn_ties_to_the_main_agent_leaves_its_continuation_armed() {
    for turn in [None, Some("another")] {
        let mut state = waiting();
        let end = native("SubagentStop", Some("c"), true);
        handled(&native("Interrupt", turn, false), &mut state, Some(&end));
        assert!(state.notifications.callers["s"].armed, "{turn:?}");
        assert!(!state.usage.active["s"].ended, "{turn:?}");
    }
    // A subagent's own end disarms the subagent alone.
    let mut state = waiting();
    handled(&native("SubagentStop", Some("c"), true), &mut state, None);
    assert!(!state.notifications.callers["child"].armed);
    assert!(state.notifications.callers["s"].armed);
    assert!(!state.usage.active["s"].ended);
}

#[test]
fn an_unnamed_interruption_read_while_a_subagent_ran_ends_no_work_of_the_main_agent() {
    let mut state = State::default();
    let child = |name| native(name, Some("t"), true);
    handled(&child("SubagentStart"), &mut state, None);
    let before = state.events.len();
    let unnamed = native("Interrupt", Some("t"), false);
    let recorded = handled(&unnamed, &mut state, Some(&child("SubagentStop")));
    assert!(recorded.caller.is_none(), "its tasks stay active");
    assert!(state.ended_tasks.is_empty());
    assert_eq!(state.events.len(), before);
    // With no subagent in sight, the same hook is the main agent's.
    let recorded = handled(&unnamed, &mut state, None);
    assert!(recorded.caller.is_some());
    assert!(!state.ended_tasks.is_empty());
}

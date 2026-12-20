//! Live connections are disposable; queued counters and checkpoints are durable.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;

use crate::yard::hosts::codex::delivery::app_server::{Connection, Notice};
use crate::yard::hosts::codex::state::{Active, Files, Source, State};
use crate::yard::hosts::codex::{Result, usage};

/// What a step's connection attempt and poll found, outside the state lock.
struct Outcome {
    attempted: Option<bool>,
    polled: Option<Result<Vec<Notice>>>,
}

#[derive(Default)]
pub struct Observer {
    connections: BTreeMap<String, (String, Connection)>,
    retry: BTreeMap<String, (String, Duration)>,
}

impl Observer {
    /// Steps each active turn of the state the tick read, and tells whether a step changed the
    /// accounting.
    pub fn tick(
        &mut self,
        files: &Files,
        active: &BTreeMap<String, Active>,
        path: Option<&Path>,
        clock: &impl loft_ports::clock::Clock,
    ) -> Result<bool> {
        self.connections
            .retain(|thread, (turn, _)| active.get(thread).is_some_and(|a| a.turn == *turn));
        self.retry.retain(|thread, _| active.contains_key(thread));
        let mut changed = false;
        for (thread, turn) in active {
            changed |= self.step(files, thread, turn, path, clock.elapsed())?;
        }
        Ok(changed)
    }

    fn attempt(
        &mut self,
        thread: &str,
        turn: &Active,
        path: Option<&Path>,
        now: Duration,
    ) -> Option<bool> {
        if turn.ended
            || turn.source == Source::Hook
            || self.connections.contains_key(thread)
            || self
                .retry
                .get(thread)
                .is_some_and(|(id, next)| id == &turn.turn && now < *next)
        {
            return None;
        }
        let connection = path.and_then(|path| Connection::connect(path, thread).ok());
        let ready = connection.is_some();
        if let Some(connection) = connection {
            self.connections
                .insert(thread.into(), (turn.turn.clone(), connection));
        }
        self.retry.insert(
            thread.into(),
            (turn.turn.clone(), now + Duration::from_secs(5)),
        );
        Some(ready)
    }

    fn step(
        &mut self,
        files: &Files,
        thread: &str,
        turn: &Active,
        path: Option<&Path>,
        now: Duration,
    ) -> Result<bool> {
        let at = crate::yard::now()
            .map_err(crate::yard::hosts::codex::message)?
            .to_string();
        let attempted = self.attempt(thread, turn, path, now);
        let polled = self.connections.get_mut(thread).map(|(_, c)| c.poll());
        if attempted.is_none() && polled.is_none() && !turn.ended {
            return Ok(false);
        }
        files.update(|state| {
            Ok(self.settle(state, thread, turn, Outcome { attempted, polled }, &at))
        })
    }

    /// Applies one turn's connection outcome to the state, and tells whether the accounting
    /// changed.
    fn settle(
        &mut self,
        state: &mut State,
        thread: &str,
        turn: &Active,
        outcome: Outcome,
        at: &str,
    ) -> bool {
        let Some(current) = state
            .usage
            .active
            .get(thread)
            .filter(|a| a.turn == turn.turn)
        else {
            return false;
        };
        // A hook can win the session lock while connect or poll is in flight.
        let previous = current.source;
        let ended = current.ended;
        if previous == Source::Hook
            || (ended && previous.unselected() && outcome.attempted.is_some())
        {
            self.connections.remove(thread);
            self.retry.remove(thread);
            if previous.unselected() {
                usage::gap(state, thread, at);
            }
            if ended {
                state.usage.active.remove(thread);
            }
            return ended;
        }
        let before = state.usage.clone();
        if let Some(ready) = outcome.attempted {
            source(state, thread, ready, at);
        }
        match outcome.polled {
            Some(Ok(notices)) => apply(state, thread, &turn.turn, notices, at),
            Some(Err(_)) => {
                self.connections.remove(thread);
                source(state, thread, false, at);
            }
            None => {}
        }
        if let Some(active) = state.usage.active.get(thread).filter(|a| a.ended) {
            if active.source.unselected() {
                usage::gap(state, thread, at);
            }
            state.usage.active.remove(thread);
            self.connections.remove(thread);
            self.retry.remove(thread);
        }
        state.usage != before
    }
}

fn source(state: &mut State, thread: &str, ready: bool, at: &str) {
    let Some(active) = state.usage.active.get_mut(thread) else {
        return;
    };
    let previous = active.source;
    active.source = match (previous, ready) {
        (Source::Hook, _) => return,
        (Source::Available | Source::Unavailable, true) => Source::Available,
        (Source::Available | Source::Unavailable, false) => Source::Unavailable,
        (_, false) => Source::Waiting,
        (Source::Pending, true) => Source::Subscribed,
        (_, true) => Source::Recovering,
    };
    if previous.socket() {
        usage::gap(state, thread, at);
    }
}

fn apply(state: &mut State, subscribed: &str, active_turn: &str, notices: Vec<Notice>, at: &str) {
    for notice in notices {
        match notice {
            Notice::Usage {
                thread,
                turn,
                usage,
            } if thread == subscribed && turn == active_turn => {
                usage::observe(state, &thread, &turn, &usage, at);
            }
            Notice::End { thread, turn } if thread == subscribed && turn == active_turn => {
                if let Some(active) = state.usage.active.get_mut(&thread) {
                    active.ended = true;
                }
            }
            _ => {}
        }
    }
}

/// How often the prompt hook looks for the worker's readiness, and how long it looks.
const READINESS_POLL: Duration = Duration::from_millis(50);
const READINESS_BOUND: Duration = Duration::from_millis(500);

/// The prompt hook never waits for delivery, and never waits while holding the state lock.
pub fn readiness(files: &Files, hook: &crate::yard::hosts::codex::translate::Hook) {
    if hook.kind() != crate::yard::hosts::codex::translate::HookKind::UserPromptSubmit {
        return;
    }
    let thread = hook.thread();
    let turn = hook.0["turn_id"].as_str();
    let clock = crate::yard::clock();
    let deadline = clock.elapsed() + READINESS_BOUND;
    while clock.elapsed() < deadline {
        if files.read().is_ok_and(|s| {
            let usage_ready = s
                .usage
                .active
                .get(thread)
                .is_none_or(|a| Some(a.turn.as_str()) != turn || a.source != Source::Pending);
            let notification_ready = s.notifications.callers.get(thread).is_none_or(|w| {
                !w.armed
                    || w.availability
                        != crate::yard::hosts::codex::notification_state::Availability::Pending
            });
            usage_ready && notification_ready
        }) {
            break;
        }
        clock.wait(READINESS_POLL.min(deadline.saturating_sub(clock.elapsed())));
    }
}

#[cfg(test)]
mod tests {
    use loft_ports::clock::SystemClock;
    use serde_json::json;

    use super::*;

    #[test]
    fn a_subscription_racing_a_completed_request_keeps_the_first_source() {
        use crate::yard::hosts::codex::translate::Hook;
        for hook_first in [true, false] {
            let mut observer = Observer::default();
            let mut state = State::default();
            let mut input = json!({"session_id":"main","turn_id":"turn","cwd":std::env::temp_dir(),"hook_event_name":"UserPromptSubmit"});
            usage::native(&Hook::read(input.clone()).unwrap(), &mut state, "now");
            let before = state.usage.active["main"].clone();
            input["hook_event_name"] = json!("PostModelRequest");
            input["request_id"] = json!("id");
            input["status"] = json!("completed");
            input["token_usage"] =
                json!({"input_tokens":11,"cached_input_tokens":1,"output_tokens":3});
            let hook = Hook::read(input).unwrap();
            if hook_first {
                usage::native(&hook, &mut state, "now");
            }
            let counts = json!({"inputTokens":22,"cachedInputTokens":1,"outputTokens":3});
            let notice = Notice::Usage {
                thread: "main".into(),
                turn: "turn".into(),
                usage: json!({"last":counts,"total":counts}),
            };
            observer.settle(
                &mut state,
                "main",
                &before,
                Outcome {
                    attempted: Some(true),
                    polled: Some(Ok(vec![notice])),
                },
                "now",
            );
            usage::native(&hook, &mut state, "now");
            assert_eq!(state.events.len(), 1);
            assert_eq!(
                state.events[0]["tokens"]["input"],
                if hook_first { 10 } else { 21 }
            );
        }
    }

    #[test]
    fn a_subscription_finishing_after_stop_cannot_hide_a_missed_turn() {
        let mut state = State::default();
        let before: Active = serde_json::from_value(json!({
            "session":"main","agent":null,"turn":"turn","dir":std::env::temp_dir(),
            "model":"fixture","ended":false,"source":"pending","gap":false
        }))
        .unwrap();
        let mut ended = before.clone();
        ended.ended = true;
        state.usage.active.insert("main".into(), ended);
        Observer::default().settle(
            &mut state,
            "main",
            &before,
            Outcome {
                attempted: Some(true),
                polled: Some(Ok(vec![])),
            },
            "now",
        );
        assert_eq!(state.events.len(), 1);
        assert!(state.events[0].get("tokens").is_none());
    }

    #[test]
    fn a_late_socket_marks_the_unobserved_start_of_the_turn() {
        let mut state = State::default();
        let initial: Active = serde_json::from_value(json!({
            "session":"main","agent":null,"turn":"turn","dir":std::env::temp_dir(),
            "model":"fixture","ended":false,"source":"pending","gap":false
        }))
        .unwrap();
        state.usage.active.insert("main".into(), initial);
        source(&mut state, "main", false, "first");
        assert!(!state.usage.active["main"].gap);
        source(&mut state, "main", true, "retry");
        assert!(!state.usage.active["main"].gap);
        let mut hooks = state.clone();
        let request = json!({"cwd":std::env::temp_dir(),"session_id":"main","turn_id":"turn",
            "hook_event_name":"PostModelRequest","request_id":"one","status":"completed",
            "token_usage":{"input_tokens":10,"cached_input_tokens":1,"output_tokens":2}});
        let hook = crate::yard::hosts::codex::translate::Hook::read(request).unwrap();
        usage::native(&hook, &mut hooks, "hook");
        assert_eq!(hooks.events.len(), 1);
        assert_eq!(hooks.events[0]["tokens"]["input"], 9);
        let counts = json!({"inputTokens":22,"cachedInputTokens":1,"outputTokens":3});
        usage::observe(
            &mut state,
            "main",
            "turn",
            &json!({"last":counts,"total":counts}),
            "request",
        );
        assert!(state.usage.active["main"].gap);
        assert_eq!(state.events.len(), 2);
    }

    #[test]
    fn session_end_allows_the_final_socket_poll_to_settle() {
        use crate::yard::hosts::codex::translate::Hook;
        for selected in [true, false] {
            let mut state = State::default();
            let mut input = json!({"session_id":"main","turn_id":"turn","cwd":std::env::temp_dir(),"hook_event_name":"UserPromptSubmit"});
            usage::native(&Hook::read(input.clone()).unwrap(), &mut state, "now");
            source(&mut state, "main", true, "ready");
            let last = json!({"inputTokens":20,"cachedInputTokens":1,"outputTokens":3});
            if selected {
                usage::observe(
                    &mut state,
                    "main",
                    "turn",
                    &json!({"last":last,"total":last}),
                    "one",
                );
            }
            let before = state.usage.active["main"].clone();
            let total = if selected {
                json!({"inputTokens":40,"cachedInputTokens":2,"outputTokens":6})
            } else {
                last.clone()
            };
            let notice = Notice::Usage {
                thread: "main".into(),
                turn: "turn".into(),
                usage: json!({"last":last,"total":total}),
            };
            for kind in ["Stop", "SessionEnd"] {
                input["hook_event_name"] = json!(kind);
                usage::native(&Hook::read(input.clone()).unwrap(), &mut state, "end");
            }
            Observer::default().settle(
                &mut state,
                "main",
                &before,
                Outcome {
                    attempted: None,
                    polled: Some(Ok(vec![notice])),
                },
                "settle",
            );
            let charged = state
                .events
                .iter()
                .filter(|e| e["tokens"]["input"] == 19)
                .count();
            assert_eq!(charged, 1 + usize::from(selected));
            assert!(state.usage.active.is_empty());
            if selected {
                assert_eq!(state.events.len(), 2);
            }
        }
    }

    #[test]
    fn accounting_reconnection_backoff_uses_the_passing_clock() {
        let clock = SystemClock::with_epoch(Some("1000")).passing_if(true);
        let active: Active = serde_json::from_value(json!({
            "session":"session","agent":null,"turn":"turn","dir":std::env::temp_dir(),
            "model":"fixture","ended":false,"source":"pending","gap":false
        }))
        .unwrap();
        let mut observer = Observer::default();
        assert_eq!(
            observer.attempt("session", &active, None, clock.elapsed()),
            Some(false)
        );
        clock.wait(Duration::from_secs(4));
        assert_eq!(
            observer.attempt("session", &active, None, clock.elapsed()),
            None
        );
        clock.wait(Duration::from_secs(1));
        assert_eq!(
            observer.attempt("session", &active, None, clock.elapsed()),
            Some(false)
        );
    }
}

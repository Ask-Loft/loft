mod cache_writes;

use serde_json::{Value, json};

use super::{native, observe};
use crate::yard::hosts::codex::hook::Hook;
use crate::yard::hosts::codex::observed::observation;
use crate::yard::hosts::codex::state::State;

fn state() -> State {
    let mut state = State::default();
    native(&Hook::read(json!({"hook_event_name":"UserPromptSubmit","session_id":"thread","turn_id":"turn","cwd":std::env::temp_dir(),"model":"model"})).unwrap(), &mut state,"now");
    state
}
fn usage(input: u64, cached: u64, output: u64) -> Value {
    let counters = json!({"inputTokens":input,"cachedInputTokens":cached,"outputTokens":output,"reasoningOutputTokens":2,"totalTokens":input+output});
    json!({"last":counters,"total":counters})
}

#[test]
fn latest_request_usage_separates_fresh_cached_and_output_without_recounting_reasoning() {
    let mut state = state();
    let mut usage = usage(100, 30, 5);
    usage["last"]["cacheWriteInputTokens"] = json!(7);
    assert!(observe(&mut state, "thread", "turn", &usage, "now"));
    assert_eq!(
        state.events[0]["tokens"],
        json!({"input":70,"cacheRead":30,"cacheWrite":7,"output":5})
    );
    assert_eq!(state.events[0]["model"], "model");
}

#[test]
fn reasoning_tokens_are_kept_apart_as_thinking_and_stay_within_the_output_count() {
    let mut state = state();
    assert!(observe(
        &mut state,
        "thread",
        "turn",
        &usage(100, 30, 5),
        "now"
    ));
    assert_eq!(state.events[0]["others"], json!({"thinking":2}));
    assert_eq!(state.events[0]["tokens"]["output"], 5);
    let mut state = self::state();
    let mut unreported = usage(100, 30, 5);
    for counts in ["last", "total"] {
        unreported[counts]
            .as_object_mut()
            .unwrap()
            .remove("reasoningOutputTokens");
    }
    assert!(observe(&mut state, "thread", "turn", &unreported, "now"));
    assert!(
        state.events[0].get("others").is_none(),
        "{}",
        state.events[0]
    );
}

#[test]
fn absent_cache_write_stays_unavailable_and_cumulative_history_is_not_imported() {
    let mut state = state();
    let mut observation = usage(100, 30, 5);
    observation["total"] = usage(10000, 3000, 500)["total"].clone();
    assert!(observe(&mut state, "thread", "turn", &observation, "now"));
    assert_eq!(
        state.events[0]["tokens"],
        json!({"input":70,"cacheRead":30,"output":5})
    );
    assert_eq!(state.events.len(), 1);
}

#[test]
fn repeated_snapshots_resets_and_context_fill_preserve_exact_request_charges() {
    let mut state = state();
    let first = usage(100, 30, 5);
    observe(&mut state, "thread", "turn", &first, "one");
    let id = state.events[0]["eventId"].clone();
    let persisted = serde_json::to_vec(&state).unwrap();
    let mut state: State = serde_json::from_slice(&persisted).unwrap();
    observe(&mut state, "thread", "turn", &first, "retry");
    assert_eq!(state.events.len(), 1);
    assert_eq!(state.events[0]["at"], "one");
    let mut fill = usage(0, 0, 0);
    fill["total"]["totalTokens"] = json!(258_400);
    observe(&mut state, "thread", "turn", &fill, "fill");
    assert_eq!(state.events.len(), 1);
    observe(&mut state, "thread", "turn", &first, "after-reset");
    assert_eq!(state.events.len(), 2);
    assert_ne!(state.events[1]["eventId"], id);
    assert_eq!(state.usage.cursors["thread"].generation, 1);
}

#[test]
fn invalid_or_foreign_usage_advances_neither_cursor_nor_outbox() {
    let mut state = state();
    for (field, value) in [
        ("inputTokens", json!(-1)),
        ("cachedInputTokens", json!(101)),
        ("outputTokens", json!(-1)),
        ("reasoningOutputTokens", json!(-1)),
        ("cacheWriteInputTokens", json!(-1)),
    ] {
        let mut invalid = usage(100, 30, 5);
        invalid["last"][field] = value;
        assert!(!observe(&mut state, "thread", "turn", &invalid, "now"));
    }
    assert!(!observe(
        &mut state,
        "foreign",
        "turn",
        &usage(100, 30, 5),
        "now"
    ));
    assert!(!observe(
        &mut state,
        "thread",
        "foreign",
        &usage(100, 30, 5),
        "now"
    ));
    assert_eq!(state.events, Vec::<Value>::new());
    assert!(state.usage.cursors.is_empty());
}

#[test]
fn skipped_observations_record_one_unavailable_request_without_guessing_counts() {
    let mut state = state();
    observe(&mut state, "thread", "turn", &usage(100, 30, 5), "one");
    let mut next = usage(100, 30, 5);
    next["total"] = usage(300, 90, 15)["total"].clone();
    observe(&mut state, "thread", "turn", &next, "three");
    assert_eq!(state.events.len(), 3);
    assert!(state.events[1].get("tokens").is_none());
    assert_eq!(state.events[2]["tokens"]["input"], 70);
    super::gap(&mut state, "thread", "again");
    assert_eq!(state.events.len(), 3);
}

fn request() -> Value {
    json!({"session_id":"thread","thread_id":"thread","turn_id":"turn","cwd":std::env::temp_dir(),
        "hook_event_name":"PostModelRequest","status":"completed","request_id":"one",
        "token_usage":{"input_tokens":100,"cached_input_tokens":30,"cache_write_input_tokens":0,"output_tokens":5}})
}

/// Tells `state` of the hook `name` of a subagent `child`.
fn subagent(state: &mut State, name: &str) {
    let hook = Hook::read(json!({"hook_event_name":name,"session_id":"thread","cwd":std::env::temp_dir(),"agent_id":"child","agent_type":"reviewer"})).unwrap();
    let observation = observation(&hook).unwrap();
    state.activity.track(hook.scene(), &observation.moment);
}

fn report(state: &mut State, value: &Value) {
    native(&Hook::read(value.clone()).unwrap(), state, "now");
}

#[test]
fn a_completed_hook_without_identifiable_usage_records_a_single_gap() {
    for (field, value) in [
        ("request_id", Value::Null),
        ("request_id", json!("  ")),
        ("token_usage", Value::Null),
        (
            "token_usage",
            json!({"input_tokens":2,"cached_input_tokens":3,"output_tokens":1}),
        ),
        (
            "token_usage",
            json!({"input_tokens":2,"cached_input_tokens":0,"output_tokens":-1}),
        ),
    ] {
        let mut state = state();
        let mut input = request();
        input[field] = value;
        report(&mut state, &input);
        report(&mut state, &input);
        assert_eq!(state.events, [] as [Value; 0]);
        let mut socket = state.clone();
        observe(&mut socket, "thread", "turn", &usage(99, 2, 1), "now");
        report(&mut socket, &request());
        assert_eq!(socket.events.len(), 1);
        assert_eq!(socket.events[0]["tokens"]["input"], 97);
        report(&mut state, &request());
        assert_eq!(state.events.len(), 2);
        assert!(state.events[0].get("tokens").is_none());
    }
}

#[test]
fn a_cached_count_above_the_input_is_accounted_for_from_neither_source() {
    // The most of an input that can be cached is all of it.
    for (input, cached, fresh) in [(1, 5, None), (5, 5, Some(0)), (5, 1, Some(4))] {
        let mut hook = request();
        hook["token_usage"] = json!({"input_tokens": input, "cached_input_tokens": cached,
            "output_tokens": 1});
        let [mut hooked, mut socketed] = [state(), state()];
        report(&mut hooked, &hook);
        observe(
            &mut socketed,
            "thread",
            "turn",
            &usage(input, cached, 1),
            "now",
        );
        for state in [hooked, socketed] {
            let counted = state
                .events
                .iter()
                .map(|event| event["tokens"]["input"].as_u64());
            let expected = Vec::from_iter(fresh.map(Some));
            assert_eq!(counted.collect::<Vec<_>>(), expected, "{cached} of {input}");
        }
    }
}

#[test]
fn only_the_matching_active_caller_and_successful_retry_can_supply_hook_usage() {
    let mut state = state();
    for (field, value) in [
        ("session_id", "other"),
        ("turn_id", "other"),
        ("thread_id", "other"),
        ("agent_id", "other"),
        ("status", "failed"),
        ("status", "cancelled"),
    ] {
        let mut input = request();
        input[field] = json!(value);
        report(&mut state, &input);
    }
    subagent(&mut state, "SubagentStart");
    let mut ambiguous = request();
    ambiguous.as_object_mut().unwrap().remove("thread_id");
    report(&mut state, &ambiguous);
    assert_eq!(state.events, [] as [Value; 0]);
    subagent(&mut state, "SubagentStop");
    report(&mut state, &request());
    assert_eq!(state.events.len(), 1);
    assert_eq!(
        state.events[0]["usageSource"],
        json!({"account":"unknown","reported":{"cacheWrite":0}})
    );
    assert!(state.events[0]["tokens"].get("cacheWrite").is_none());
    state.usage.active.get_mut("thread").unwrap().ended = true;
    let mut late = request();
    late["request_id"] = json!("late");
    report(&mut state, &late);
    assert_eq!(state.events.len(), 1);
}

#[test]
fn a_repeated_snapshot_and_context_fill_cannot_choose_the_socket() {
    let mut state = state();
    let first = usage(99, 2, 1);
    observe(&mut state, "thread", "turn", &first, "now");
    let mut next = request();
    next["hook_event_name"] = json!("UserPromptSubmit");
    next["turn_id"] = json!("two");
    report(&mut state, &next);
    observe(&mut state, "thread", "two", &first, "retry");
    observe(&mut state, "thread", "two", &usage(0, 0, 0), "fill");
    let mut hook = request();
    hook["turn_id"] = json!("two");
    report(&mut state, &hook);
    observe(&mut state, "thread", "two", &usage(110, 3, 5), "late");
    assert_eq!(state.events.len(), 2);
    assert_eq!(state.events[1]["tokens"]["input"], 70);
}

#[test]
fn the_socket_resumes_after_a_hook_turn_without_inventing_a_gap() {
    let mut state = state();
    state.usage.active.get_mut("thread").unwrap().source = super::Source::Available;
    observe(&mut state, "thread", "turn", &usage(100, 30, 5), "now");
    let mut next = request();
    next["hook_event_name"] = json!("UserPromptSubmit");
    next["turn_id"] = json!("two");
    report(&mut state, &next);
    let mut native = request();
    native["turn_id"] = json!("two");
    report(&mut state, &native);
    next["turn_id"] = json!("three");
    report(&mut state, &next);
    let mut last = usage(100, 30, 5);
    last["total"] = usage(300, 90, 15)["total"].clone();
    assert!(observe(&mut state, "thread", "three", &last, "now"));
    assert_eq!(state.events.len(), 3);
    assert!(state.events.iter().all(|e| e["tokens"]["input"] == 70));
}

#[test]
fn the_same_hook_request_keeps_its_identity_across_delivery_and_apart_from_socket_events() {
    let mut first = state();
    report(&mut first, &request());
    let id = first.events.pop().unwrap()["eventId"].clone();
    assert!(id.is_string());
    let mut restored: State = serde_json::from_slice(&serde_json::to_vec(&first).unwrap()).unwrap();
    report(&mut restored, &request());
    assert_eq!(restored.events, [] as [Value; 0]);
    let mut independent = state();
    report(&mut independent, &request());
    assert_eq!(independent.events[0]["eventId"], id);
    let mut socket = state();
    observe(&mut socket, "thread", "turn", &usage(100, 30, 5), "now");
    assert_ne!(socket.events[0]["eventId"], id);
}

#[test]
fn an_unidentified_subagent_end_does_not_close_the_parent_usage_source() {
    let mut state = state();
    report(&mut state, &request());
    let mut end = request();
    end["hook_event_name"] = json!("SubagentStop");
    end.as_object_mut().unwrap().remove("turn_id");
    end.as_object_mut().unwrap().remove("thread_id");
    report(&mut state, &end);
    let mut second = request();
    second["request_id"] = json!("two");
    report(&mut state, &second);
    assert_eq!(state.events.len(), 2);
}

#[test]
fn a_contradictory_prompt_thread_cannot_authorize_a_request() {
    let mut state = State::default();
    let mut prompt = request();
    prompt["hook_event_name"] = json!("UserPromptSubmit");
    prompt["thread_id"] = json!("different");
    report(&mut state, &prompt);
    report(&mut state, &request());
    assert_eq!(state.events, [] as [Value; 0]);
}

#[test]
fn a_subagent_end_closes_only_the_identified_turn() {
    let mut state = state();
    let mut prompt = request();
    prompt["hook_event_name"] = json!("UserPromptSubmit");
    prompt["agent_type"] = json!("reviewer");
    for id in ["child", "sibling"] {
        prompt["agent_id"] = json!(id);
        prompt["thread_id"] = json!(id);
        report(&mut state, &prompt);
    }
    prompt["hook_event_name"] = json!("SubagentStop");
    report(&mut state, &prompt);
    assert!(state.usage.active["sibling"].ended);
    assert!(!state.usage.active["child"].ended);
    assert!(!state.usage.active["thread"].ended);
    prompt["hook_event_name"] = json!("SessionEnd");
    prompt.as_object_mut().unwrap().remove("agent_id");
    report(&mut state, &prompt);
    assert_eq!(state.events.len(), 3);
    assert!(state.usage.active.is_empty());
}

#[test]
fn session_end_preserves_an_uncovered_turn_without_a_worker_tick() {
    let mut state = state();
    state.usage.active.get_mut("thread").unwrap().source = super::Source::Waiting;
    let mut end = request();
    end["hook_event_name"] = json!("SessionEnd");
    report(&mut state, &end);
    assert_eq!(state.events.len(), 1);
    assert!(state.events[0].get("tokens").is_none());
}

#[test]
fn a_context_reset_between_turns_allows_the_same_request_counts_again() {
    let mut state = state();
    let first = usage(100, 30, 5);
    observe(&mut state, "thread", "turn", &first, "one");
    let mut next = request();
    next["hook_event_name"] = json!("UserPromptSubmit");
    next["turn_id"] = json!("two");
    report(&mut state, &next);
    observe(&mut state, "thread", "two", &usage(0, 0, 0), "reset");
    assert!(state.usage.active["thread"].source.unselected());
    observe(&mut state, "thread", "two", &first, "two");
    assert_eq!(state.events.len(), 2);
    assert_eq!(state.usage.cursors["thread"].generation, 1);
}

#[test]
fn a_snapshot_smaller_than_its_request_leaves_the_hook_eligible() {
    for (field, value) in [
        ("inputTokens", 90),
        ("cachedInputTokens", 20),
        ("cachedInputTokens", 60),
        ("outputTokens", 2),
        ("cacheWriteInputTokens", 1),
        ("reasoningOutputTokens", 1),
        ("totalTokens", 90),
    ] {
        let mut state = state();
        let mut impossible = usage(100, 30, 5);
        impossible["last"]["cacheWriteInputTokens"] = json!(2);
        impossible["total"][field] = json!(value);
        assert!(
            !observe(&mut state, "thread", "turn", &impossible, "bad"),
            "{field}"
        );
        report(&mut state, &request());
        assert_eq!(state.events.len(), 1);
        assert_eq!(state.events[0]["tokens"]["input"], 70);
        assert!(!state.usage.cursors.contains_key("thread"));
    }
}

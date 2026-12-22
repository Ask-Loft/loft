//! Persisted accounting metadata. Raw app-server messages never enter the outbox.

pub mod observer;

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::commands::Caller;
use super::delivery::account::Account;
use super::hook::{Hook, HookKind, PROVIDER};
use super::state::{Active, Counters, Cursor, Source, State};
use crate::yard::hosts::translator;
use crate::yard::session::digest::json_hex;

/// Both sources have the same accounting rules but different field names.
fn counters(value: &Value, source: Fields) -> Option<Counters> {
    let [input, cached, write, output, reasoning, total] = match source {
        Fields::Socket => [
            "inputTokens",
            "cachedInputTokens",
            "cacheWriteInputTokens",
            "outputTokens",
            "reasoningOutputTokens",
            "totalTokens",
        ],
        Fields::Hook => [
            "input_tokens",
            "cached_input_tokens",
            "cache_write_input_tokens",
            "output_tokens",
            "reasoning_output_tokens",
            "total_tokens",
        ],
    };
    let read = Counters {
        input: value[input].as_u64()?,
        cached: value[cached].as_u64()?,
        write: match value.get(write) {
            Some(value) => Some(value.as_u64()?),
            None => None,
        },
        output: value[output].as_u64()?,
    };
    if read.cached > read.input {
        return None;
    }
    for key in [reasoning, total] {
        if value.get(key).is_some_and(|v| v.as_u64().is_none()) {
            return None;
        }
    }
    Some(read)
}

#[derive(Clone, Copy)]
enum Fields {
    Socket,
    Hook,
}

/// Whether `counters` count nothing.
fn zero(counters: &Counters) -> bool {
    counters.input == 0 && counters.output == 0 && counters.write.unwrap_or(0) == 0
}

/// Whether `total` counts less than `previous` did, as after a reset.
fn any_lower(total: &Counters, previous: &Counters) -> bool {
    total.input < previous.input
        || total.cached < previous.cached
        || total.output < previous.output
        || total.write.zip(previous.write).is_some_and(|(a, b)| a < b)
}

/// Whether `total` grew by more than `last` since `previous`, as when a report was skipped.
fn skips(total: &Counters, previous: &Counters, last: &Counters) -> bool {
    total.input.saturating_sub(previous.input) > last.input
        || total.output.saturating_sub(previous.output) > last.output
}

/// The tokens and their source, classified by [`classify`].
fn tokens(counters: &Counters, account: Account) -> (Value, Value) {
    let mut tokens = PROVIDER.tokens(&translator::Counters {
        input: Some(counters.input - counters.cached),
        cache_read: Some(counters.cached),
        cache_write: counters.write,
        output: Some(counters.output),
    });
    let mut source = json!({"account":account});
    classify(&mut tokens, &mut source, account);
    (tokens, source)
}

/// The rule of a measured cache-write count, and the only one `loft` keeps: a count is measured
/// when positive, or when a verified API-key `account` reports zero. Any other zero leaves
/// `tokens` for `source`'s `reported`; gives whether it moved one.
pub fn classify(tokens: &mut Value, source: &mut Value, account: Account) -> bool {
    if account == Account::ApiKey || tokens["cacheWrite"] != 0 {
        return false;
    }
    let Some(write) = tokens.as_object_mut().and_then(|t| t.remove("cacheWrite")) else {
        return false;
    };
    if !source.is_object() {
        *source = json!({});
    }
    source["reported"] = json!({ "cacheWrite": write });
    true
}

/// [`classify`] applied to a request or compaction `event`, by the account its own
/// `usageSource` names; every other field is kept. Gives whether it moved a count.
pub fn classify_event(event: &mut Value) -> bool {
    if !matches!(event["kind"].as_str(), Some("request" | "compaction")) {
        return false;
    }
    let account = Account::source(&event["usageSource"]["account"]);
    let Some(fields) = event.as_object_mut() else {
        return false;
    };
    let (Some(mut tokens), mut source) = (
        fields.get("tokens").cloned(),
        fields.get("usageSource").cloned().unwrap_or(Value::Null),
    ) else {
        return false;
    };
    if !classify(&mut tokens, &mut source, account) {
        return false;
    }
    fields.insert("tokens".to_owned(), tokens);
    fields.insert("usageSource".to_owned(), source);
    true
}

/// Accounts for `hook` in `state`. An end that names no agent closes the main agent's turn only
/// where it is `owned`, known to be the main agent's.
pub fn record(hook: &Hook, state: &mut State, owned: bool) -> super::Result<()> {
    if hook.kind().ends()
        || matches!(
            hook.kind(),
            HookKind::PostModelRequest | HookKind::UserPromptSubmit
        )
    {
        let at = crate::yard::now().map_err(crate::yard::failure::Failure::message)?;
        if owned || hook.is_subagent() || !hook.kind().ends() {
            native(hook, state, &at.to_string());
        }
    }
    Ok(())
}

fn native(hook: &Hook, state: &mut State, at: &str) {
    if hook.kind() == HookKind::PostModelRequest {
        completed(hook, state, at);
        return;
    }
    let thread = hook.thread();
    if hook.kind() == HookKind::SessionEnd {
        end_session(state, at);
        return;
    }
    if matches!(
        hook.kind(),
        HookKind::Stop | HookKind::Interrupt | HookKind::SubagentStop
    ) {
        if let Some(turn) = state.usage.active.get_mut(thread)
            && hook.0["turn_id"].as_str().is_none_or(|id| id == turn.turn)
        {
            turn.ended = true;
            // Keep the gap ahead of turn.end even when the worker is offline.
            if matches!(turn.source, Source::Pending | Source::Waiting) {
                gap(state, thread, at);
            }
        }
        return;
    }
    if hook.kind() != HookKind::UserPromptSubmit
        || hook.0.get("thread_id").is_some_and(|id| id != thread)
    {
        return;
    }
    let Some(caller) = hook.caller(state) else {
        return;
    };
    let Some(turn) = hook.0["turn_id"].as_str().filter(|id| !id.is_empty()) else {
        return;
    };
    if state
        .usage
        .active
        .get(thread)
        .is_some_and(|active| active.turn == turn)
    {
        return;
    }
    // A prompt can replace the last turn before the worker sees its end.
    if state
        .usage
        .active
        .get(thread)
        .is_some_and(|a| a.source.unselected())
    {
        gap(state, thread, at);
    }
    state.usage.active.insert(
        thread.into(),
        Active {
            session: caller.session,
            agent: caller.agent,
            turn: turn.into(),
            dir: hook.dir().into(),
            model: hook.0["model"].as_str().unwrap_or("unknown").into(),
            ended: false,
            source: Source::Pending,
            gap: false,
            incomplete_hook: false,
            requests: BTreeSet::new(),
        },
    );
}

fn end_session(state: &mut State, at: &str) {
    // SessionEnd may be the last writer. Save uncovered gaps now, but
    // let the worker settle a final poll on any existing connection.
    let uncovered: Vec<_> = state
        .usage
        .active
        .iter()
        .filter(|(_, turn)| turn.source.unselected())
        .map(|(thread, _)| thread.clone())
        .collect();
    for thread in uncovered {
        gap(state, &thread, at);
    }
    state.usage.active.retain(|_, turn| {
        turn.ended = true;
        matches!(
            turn.source,
            Source::Subscribed | Source::Recovering | Source::Available
        )
    });
}

/// Called under the same lock as the observer's first matching request.
fn completed(hook: &Hook, state: &mut State, at: &str) {
    let raw = &hook.0;
    let thread = hook.thread();
    if raw["status"] != "completed"
        || raw.get("thread_id").is_some_and(|id| id != thread)
        || (raw.get("thread_id").is_none()
            && raw.get("agent_id").is_none()
            && state.activity.runs_subagents())
    {
        return;
    }
    let Some(caller) = hook.caller(state) else {
        return;
    };
    let Some(turn) = state.usage.active.get_mut(thread) else {
        return;
    };
    if turn.ended
        || turn.source.socket()
        || turn.session != caller.session
        || turn.agent != caller.agent
        || raw["turn_id"] != turn.turn
    {
        return;
    }
    let id = raw["request_id"].as_str().filter(|s| !s.trim().is_empty());
    let Some(id) = id else {
        incomplete(state, thread, at);
        return;
    };
    let key = identity(&json!(["hook", turn.session, turn.agent, turn.turn, id]));
    if turn.requests.contains(&key) {
        return;
    }
    let Some(counts) = counters(&raw["token_usage"], Fields::Hook) else {
        incomplete(state, thread, at);
        return;
    };
    let missing = turn.incomplete_hook;
    turn.source = Source::Hook;
    turn.requests.insert(key.clone());
    // The next socket snapshot includes these requests, so it cannot be
    // compared with the last socket turn to infer missed observations.
    state.usage.cursors.remove(thread);
    let mut request = event(turn, at, &key);
    if let Some(model) = raw["model"].as_str().filter(|s| !s.is_empty()) {
        request["model"] = json!(model);
    }
    (request["tokens"], request["usageSource"]) = tokens(&counts, Account::Unknown);
    if missing {
        gap(state, thread, at);
    }
    state.keep(vec![request]);
}

fn incomplete(state: &mut State, thread: &str, at: &str) {
    if let Some(turn) = state.usage.active.get_mut(thread) {
        turn.incomplete_hook = true;
        if turn.source == Source::Hook {
            gap(state, thread, at);
        }
    }
}

fn event(turn: &Active, at: &str, id: &str) -> Value {
    let caller = Caller {
        session: turn.session.clone(),
        agent: turn.agent.clone(),
    };
    let agent = caller.agent();
    let mut event = translator::event("request", &agent, &turn.dir, Some(&turn.turn), at);
    event["eventId"] = json!(id);
    event["model"] = json!(turn.model);
    event
}

fn identity(value: &Value) -> String {
    format!("codex-usage-{}", json_hex(value))
}

pub fn gap(state: &mut State, thread: &str, at: &str) {
    let Some(turn) = state.usage.active.get_mut(thread) else {
        return;
    };
    if turn.gap {
        return;
    }
    turn.gap = true;
    let id = identity(&json!([thread, turn.turn, "gap"]));
    let event = event(turn, at, &id);
    state.keep(vec![event]);
}

/// Queue and checkpoint in memory together; the caller persists both under `Files::lock`.
pub fn observe(state: &mut State, thread: &str, turn: &str, usage: &Value, at: &str) -> bool {
    let Some(active) = state
        .usage
        .active
        .get_mut(thread)
        .filter(|active| active.turn == turn && active.source != Source::Hook)
    else {
        return false;
    };
    let (Some(last), Some(total)) = (
        counters(&usage["last"], Fields::Socket),
        counters(&usage["total"], Fields::Socket),
    ) else {
        return false;
    };
    if any_lower(&total, &last)
        || total.input - total.cached < last.input - last.cached
        || ["totalTokens", "reasoningOutputTokens"].iter().any(|key| {
            usage["total"][key]
                .as_u64()
                .zip(usage["last"][key].as_u64())
                .is_some_and(|(sum, latest)| sum < latest)
        })
    {
        return false;
    }
    let previous = state.usage.cursors.get(thread);
    if previous.is_some_and(|p| p.snapshot == total) {
        return true;
    }
    let reset = previous.is_some_and(|p| any_lower(&total, &p.snapshot));
    let generation = previous.map_or(0, |p| p.generation + u64::from(reset));
    let skipped = !reset && previous.is_some_and(|p| skips(&total, &p.snapshot, &last));
    let checkpoint = Cursor {
        generation,
        snapshot: total,
    };
    if zero(&last) {
        // A context fill can reset the totals without reporting a request.
        if reset || active.source.socket() {
            state.usage.cursors.insert(thread.into(), checkpoint);
        }
        return true;
    }
    let late = matches!(active.source, Source::Recovering | Source::Waiting);
    active.source = Source::Available;
    let id = identity(&json!([thread, turn, generation, checkpoint.snapshot]));
    let mut request = event(active, at, &id);
    (request["tokens"], request["usageSource"]) = tokens(&last, Account::source(&usage["account"]));
    // Codex reports its reasoning tokens apart, and within the output count as well.
    if let Some(thinking) = usage["last"]["reasoningOutputTokens"].as_u64() {
        request["others"] = json!({ "thinking": thinking });
    }
    if late || skipped {
        gap(state, thread, at);
    }
    state.usage.cursors.insert(thread.into(), checkpoint);
    state.keep(vec![request]);
    true
}

#[cfg(test)]
mod tests;

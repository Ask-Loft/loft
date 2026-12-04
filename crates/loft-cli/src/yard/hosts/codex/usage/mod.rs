//! Persisted accounting metadata. Raw app-server messages never enter the outbox.

pub mod observer;

use serde_json::{Value, json};

use super::delivery::account::Account;
use super::state::{Active, Counters, Cursor, Source, State};
use super::translate::{Hook, HookKind, envelope};
use crate::yard::session::digest::json_hex;

/// The counters `value` gives, where every count reads and the cached count is within the input.
fn counters(value: &Value) -> Option<Counters> {
    let read = Counters {
        input: value["inputTokens"].as_u64()?,
        cached: value["cachedInputTokens"].as_u64()?,
        write: match value.get("cacheWriteInputTokens") {
            Some(value) => Some(value.as_u64()?),
            None => None,
        },
        output: value["outputTokens"].as_u64()?,
    };
    if read.cached > read.input {
        return None;
    }
    for key in ["reasoningOutputTokens", "totalTokens"] {
        if value.get(key).is_some_and(|v| v.as_u64().is_none()) {
            return None;
        }
    }
    Some(read)
}

/// Whether `counters` count nothing.
fn zero(counters: &Counters) -> bool {
    counters.input == 0 && counters.output == 0 && counters.write.unwrap_or(0) == 0
}

/// Whether `total` counts less than `previous` did, as after a reset.
fn was_reset(total: &Counters, previous: &Counters) -> bool {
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
    let input = counters.input - counters.cached;
    let mut tokens =
        json!({"input": input, "cacheRead": counters.cached, "output": counters.output});
    let mut source = json!({"account":account});
    if let Some(write) = counters.write {
        tokens["cacheWrite"] = json!(write);
    }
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

pub fn native(hook: &Hook, state: &mut State) {
    let thread = hook.thread();
    if hook.kind() == HookKind::SessionEnd {
        for turn in state.usage.active.values_mut() {
            turn.ended = true;
        }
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
        }
        return;
    }
    if hook.kind() != HookKind::UserPromptSubmit {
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
        },
    );
}

fn event(turn: &Active, at: &str, id: &str) -> Value {
    let mut event = envelope(
        "request",
        (&turn.session, &turn.dir),
        turn.agent.as_ref(),
        Some(&turn.turn),
        at,
    );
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
        .get(thread)
        .filter(|active| active.turn == turn)
    else {
        return false;
    };
    let (Some(last), Some(total)) = (counters(&usage["last"]), counters(&usage["total"])) else {
        return false;
    };
    let previous = state.usage.cursors.get(thread);
    if previous.is_some_and(|p| p.snapshot == total) {
        return true;
    }
    let reset = previous.is_some_and(|p| was_reset(&total, &p.snapshot));
    let generation = previous.map_or(0, |p| p.generation + u64::from(reset));
    let skipped = !reset && previous.is_some_and(|p| skips(&total, &p.snapshot, &last));
    let id = identity(&json!([thread, turn, generation, total]));
    let mut request = event(active, at, &id);
    (request["tokens"], request["usageSource"]) = tokens(&last, Account::source(&usage["account"]));
    // Codex reports its reasoning tokens apart, and within the output count as well.
    if let Some(thinking) = usage["last"]["reasoningOutputTokens"].as_u64() {
        request["others"] = json!({ "thinking": thinking });
    }
    if skipped {
        gap(state, thread, at);
    }
    state.usage.cursors.insert(
        thread.into(),
        Cursor {
            generation,
            snapshot: total,
        },
    );
    if !zero(&last) {
        state.keep(vec![request]);
    }
    true
}

#[cfg(test)]
mod tests;

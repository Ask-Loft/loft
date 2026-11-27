//! Whether `spec/` holds a change, heard at each `PostToolUse` (the Feature "Keep each agent's
//! mode"): an agent leaves `spec` once a tool call of its ends with `spec/` holding no change.
//! Each agent's last `true` answer is kept in `~/.yard/claude/spec.json`, and a change of it is
//! a `spec.state` event of that agent; an agent with no answer kept has seen no change. The
//! answer comes from git, for the tree that holds `spec/` at or above the agent's working tree.

use std::path::Path;

use serde_json::{Value, json};
use yardlog::{Agent, Time};

use super::hook::Hook;
use super::store::{SPEC, Store};
use crate::yard::event;

/// The `spec.state` event `hook` makes, where it ends a tool call and its agent's last answer
/// changed; none where no tree at or above its directory holds a specification. Only a `true`
/// answer is kept: an agent with none kept has seen no change.
pub fn heard(hook: &Hook, at: Time) -> Result<Option<Value>, String> {
    if hook.event() != "PostToolUse" {
        return Ok(None);
    }
    let Some(store) = Store::of_home() else {
        return Ok(None);
    };
    let agent = hook.agent();
    let Some((root, changed)) = crate::yard::spec_state::changed(Some(&agent), hook.dir()) else {
        return Ok(None);
    };
    let edited = edited_under(hook, &root.join("spec"));
    let key = key(&agent);
    let moved = store.update(SPEC, |kept| {
        let was = if changed {
            kept.insert(key, true.into()).is_some()
        } else {
            kept.remove(&key).is_some()
        };
        crate::yard::spec_state::news(was, changed, edited)
    })?;
    Ok(moved.then(|| {
        let dir = hook.dir().display().to_string();
        let mut event = event::agent_event(&agent, &dir, "spec.state", at);
        event["changed"] = json!(changed);
        event
    }))
}

/// Forgets the answers kept for the session's agents as it ends.
pub fn forget(hook: &Hook) -> Result<(), String> {
    let Some(store) = Store::of_home().filter(|store| store.holds(SPEC)) else {
        return Ok(());
    };
    let session = format!("{}/", hook.session());
    store.update(SPEC, |kept| {
        kept.retain(|key, _| !key.starts_with(&session));
    })
}

/// The key of `agent`'s answer: its session, and its agent id or `main`.
fn key(agent: &Agent) -> String {
    let id = agent
        .subagent
        .as_ref()
        .map_or("main", |sub| sub.id.as_str());
    format!("{}/{id}", agent.session)
}

/// Whether the tool call `hook` ends edited a file under `spec`, by the path its input names.
fn edited_under(hook: &Hook, spec: &Path) -> bool {
    let input = &hook.raw()["tool_input"];
    let Some(path) = ["file_path", "notebook_path"]
        .iter()
        .find_map(|field| input[field].as_str())
    else {
        return false;
    };
    let path = Path::new(path);
    if path.starts_with(spec) {
        return true;
    }
    // A file the call removed has no real path of its own; its directory still does.
    let real = path
        .canonicalize()
        .ok()
        .or_else(|| Some(path.parent()?.canonicalize().ok()?.join(path.file_name()?)));
    real.zip(spec.canonicalize().ok())
        .is_some_and(|(path, spec)| path.starts_with(spec))
}

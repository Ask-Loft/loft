//! Whether `spec/` holds a change, heard at each `PostToolUse` (the Feature "Keep each agent's
//! mode"): an agent leaves `spec` once a tool call of its ends with `spec/` holding no change.
//! Each agent's last answer is kept in `~/.yard/claude/spec.json`, and a change of it is a
//! `spec.state` event of that agent; an agent first heard counts as having seen no change. The
//! answer comes from git, for the tree that holds `spec/` above the agent's working directory.

use std::path::{Path, PathBuf};

use loftspec_store::repository::GitCommand;
use serde_json::{Value, json};
use yardlog::Time;
use yardlog_store::home::Home;

use super::hook::Hook;
use super::store::{SPEC, Store};
use crate::yard::working_tree;

/// The `spec.state` event `hook` makes, where it ends a tool call and its agent's last answer
/// changed; none where no tree above its directory holds a specification.
pub fn heard(hook: &Hook, at: Time) -> Result<Option<Value>, String> {
    if hook.event() != "PostToolUse" {
        return Ok(None);
    }
    let agent = hook.agent();
    let dir = working_tree::resolve(Home::from_env().as_ref(), &agent, hook.dir())
        .unwrap_or_else(|_| hook.dir().to_owned());
    let Some(root) = holding_spec(&dir) else {
        return Ok(None);
    };
    let changed = GitCommand::default()
        .spec_changed(&root)
        .map_err(|error| error.to_string())?;
    let Some(store) = Store::of_home() else {
        return Ok(None);
    };
    let moved = store.update(SPEC, |kept| {
        let was = kept.insert(key(hook), changed.into());
        was.and_then(|was| was.as_bool()).unwrap_or(false) != changed
    })?;
    Ok(moved.then(|| {
        let mut event = hook.agent_event("spec.state", at);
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

/// The key of the hook's agent: its session, and its agent id or `main`.
fn key(hook: &Hook) -> String {
    format!(
        "{}/{}",
        hook.session(),
        hook.field("agent_id").unwrap_or("main")
    )
}

/// The nearest directory at or above `dir` that holds `spec/loftspec.yaml`.
fn holding_spec(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|each| each.join("spec").join("loftspec.yaml").is_file())
        .map(Path::to_path_buf)
}

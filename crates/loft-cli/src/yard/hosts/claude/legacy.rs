//! What a `loft` before the Yard translator kept of each Claude Code session, carried on into
//! the session's activity the first time a command hook of it is translated: its plan mode in
//! `~/.yard/claude/modes.json`, each agent's last answer to whether `spec/` holds a change in
//! `spec.json`, by `<session>/<agent id or main>`, and the commit checked out before each of its
//! watched shell calls in `heads/<session>/<call>`. Only the session's own entries are taken, and
//! only once its activity is saved, so that a session that ends or comes back under its id finds
//! nothing of them and one whose activity cannot be saved loses nothing.

use std::fs;
use std::path::Path;

use loft_ports::sync::replace_synced;
use serde_json::{Map, Value, json};

use super::store::Store;
use crate::yard::session::guard::Before;

/// Each session's plan mode, by its id.
const MODES: &str = "modes.json";

/// Each agent's last answer for `spec/`, by its session and agent.
const SPEC: &str = "spec.json";

/// The folder of the commits before each session's watched shell calls.
const HEADS: &str = "heads";

/// The field of the session's activity that holds the commits taken from [`HEADS`], by the names of
/// their files.
const MIGRATED: &str = "migrated";

/// The most shell calls whose commit a session keeps at once, as the translator keeps them.
const WATCHED: usize = 64;

/// Carries what was kept of `session` before into its activity file `path`, where it has none
/// yet: under one lock, read whole, then saved, and only once it is saved taken from the files
/// that kept it, so that a failed save leaves it all for the next hook. Why it could not, where
/// it was kept and could not be saved.
pub fn carry(store: &Store, session: &str, path: &Path) -> Result<(), String> {
    if path.exists() || !kept(store) {
        return Ok(());
    }
    store.locked(|| {
        if path.exists() {
            return Ok(());
        }
        let Some(activity) = read(store, session) else {
            return Ok(());
        };
        let bytes = crate::yard::home_json::bytes(&activity);
        let dir = path.parent().ok_or("the activity has no folder")?;
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        replace_synced(path, &bytes, true).map_err(|error| error.to_string())?;
        clear(store, session);
        Ok(())
    })?
}

/// Forgets what was kept of `session` before, as it ends.
pub fn forget(store: &Store, session: &str) {
    if kept(store) {
        let _ = store.locked(|| clear(store, session));
    }
}

/// Whether anything an earlier `loft` kept is left.
fn kept(store: &Store) -> bool {
    store.holds(MODES) || store.holds(SPEC) || store.path(HEADS).is_dir()
}

/// What was kept of `session`, as its activity holds it; none where nothing was.
fn read(store: &Store, session: &str) -> Option<Value> {
    let mut activity = Map::new();
    let planning = store.peek(MODES).remove(session);
    if let Some(planning) = planning.and_then(|planning| planning.as_bool()) {
        activity.insert("planning".to_owned(), json!(planning));
    }
    let prefix = format!("{session}/");
    let spec: Map<String, Value> = store
        .peek(SPEC)
        .into_iter()
        .filter_map(|(key, changed)| {
            let agent = key.strip_prefix(&prefix)?;
            Some((agent.to_owned(), json!(changed.as_bool()?)))
        })
        .collect();
    if !spec.is_empty() {
        activity.insert("spec".to_owned(), Value::Object(spec));
    }
    let heads = heads(store, session);
    if !heads.is_empty() {
        activity.insert(MIGRATED.to_owned(), json!(heads));
    }
    (!activity.is_empty()).then_some(Value::Object(activity))
}

/// Takes what was kept of `session` from the files that kept it: its entries, a file left with
/// none, and its folder of commits. Run under the store's lock.
fn clear(store: &Store, session: &str) {
    let prefix = format!("{session}/");
    remove(store, MODES, |key| key == session);
    remove(store, SPEC, |key| key.starts_with(&prefix));
    let _ = fs::remove_dir_all(store.path(HEADS).join(file_name(session)));
    let _ = fs::remove_dir(store.path(HEADS));
}

/// Removes the entries of `file` whose keys `mine` picks, and the file once it keeps nothing.
fn remove(store: &Store, file: &str, mine: impl Fn(&str) -> bool) {
    let kept = store.peek(file);
    if !kept.keys().any(|key| mine(key)) {
        return;
    }
    let left: Map<String, Value> = kept.into_iter().filter(|(key, _)| !mine(key)).collect();
    let path = store.path(file);
    if left.is_empty() {
        let _ = fs::remove_file(&path);
    } else {
        let _ = replace_synced(&path, &crate::yard::home_json::bytes(&left), true);
    }
}

/// The commits checked out before the session's watched shell calls, by the names of their files,
/// which are the calls' ids as [`file_name`] writes them, oldest first and at most [`WATCHED`]; a file that holds no commit is passed over.
fn heads(store: &Store, session: &str) -> Vec<(String, Before)> {
    let dir = store.path(HEADS).join(file_name(session));
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut kept: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let written = entry.metadata().ok()?.modified().ok()?;
            let before = serde_json::from_slice::<Before>(&fs::read(entry.path()).ok()?).ok()?;
            Some((written, entry.file_name().into_string().ok()?, before))
        })
        .collect();
    // The files are ordered by when they were written, which tells no time of its own.
    kept.sort_by_key(|(written, ..)| *written);
    let over = kept.len().saturating_sub(WATCHED);
    kept.into_iter()
        .skip(over)
        .map(|(_, name, before)| (name, before))
        .collect()
}

/// `name` as the earlier `loft` named its file: every character but a letter, a digit and `-`
/// replaced by `_`.
pub fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

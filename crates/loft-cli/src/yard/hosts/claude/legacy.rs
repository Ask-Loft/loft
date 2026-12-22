//! What a `loft` before the Yard translator kept of each Claude Code session, carried on into
//! the session's activity the first time a command hook of it is translated: its plan mode in
//! `~/.yard/claude/modes.json`, each agent's last answer to whether `spec/` holds a change in
//! `spec.json`, by `<session>/<agent id or main>`, the commit checked out before each of its
//! watched shell calls in `heads/<session>/<call>`, and the runs of declared checks each shell call
//! started in `runs/<session>/<call>`, a key on each line. Only the session's own entries are taken, and
//! only once its activity is saved, so that a session that ends or comes back under its id finds
//! nothing of them and one whose activity cannot be saved loses nothing.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};

use super::store::Store;
use crate::yard::commands::assembly::run::run_key;
use crate::yard::hosts::translator::WATCHED;
use crate::yard::session::guard::Before;

/// Each session's plan mode, by its id.
const MODES: &str = "modes.json";

/// Each agent's last answer for `spec/`, by its session and agent.
const SPEC: &str = "spec.json";

/// The folder of the commits before each session's watched shell calls.
const HEADS: &str = "heads";

/// The folder of the runs each session's shell calls started.
const RUNS: &str = "runs";

/// A folder of a file for each call.
struct Folder {
    name: &'static str,
    /// The field of the session's activity that holds what is taken from it, by its files' names.
    field: &'static str,
    /// What a file of it keeps of its call, as the activity holds it; none where it holds nothing.
    read: fn(&[u8]) -> Option<Value>,
}

const FOLDERS: [Folder; 2] = [
    Folder {
        name: HEADS,
        field: "migrated",
        read: |file| Some(json!(serde_json::from_slice::<Before>(file).ok()?)),
    },
    Folder {
        name: RUNS,
        field: "migrated_runs",
        read: |file| {
            let runs = std::str::from_utf8(file).ok()?.lines();
            let runs: Vec<&str> = runs.filter(|run| run_key(run).is_some()).collect();
            (!runs.is_empty()).then(|| json!(runs))
        },
    },
];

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
        let dir = path.parent().ok_or("the activity has no folder")?;
        fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        Store::save(path, &activity)?;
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
    let folder = |folder: &Folder| store.path(folder.name).is_dir();
    store.holds(MODES) || store.holds(SPEC) || FOLDERS.iter().any(folder)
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
    for folder in &FOLDERS {
        let calls = calls(store, session, folder);
        if !calls.is_empty() {
            activity.insert(folder.field.to_owned(), json!(calls));
        }
    }
    (!activity.is_empty()).then_some(Value::Object(activity))
}

/// Takes what was kept of `session` from the files that kept it: its entries, a file left with
/// none, and its own folders. Run under the store's lock.
fn clear(store: &Store, session: &str) {
    let prefix = format!("{session}/");
    remove(store, MODES, |key| key == session);
    remove(store, SPEC, |key| key.starts_with(&prefix));
    for folder in FOLDERS.map(|folder| folder.name) {
        let _ = fs::remove_dir_all(store.path(folder).join(file_name(session)));
        // One that holds another session's stays.
        let _ = fs::remove_dir(store.path(folder));
    }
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
        let _ = Store::save(&path, &left);
    }
}

/// What `folder` keeps of the session's shell calls, by the names of their files, which are the
/// calls' ids as [`file_name`] writes them, oldest first and at most [`WATCHED`]; a file that holds
/// nothing of a call is passed over.
fn calls(store: &Store, session: &str, folder: &Folder) -> Vec<(String, Value)> {
    let dir = store.path(folder.name).join(file_name(session));
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut kept: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let written = entry.metadata().ok()?.modified().ok()?;
            let call = (folder.read)(&fs::read(entry.path()).ok()?)?;
            Some((written, entry.file_name().into_string().ok()?, call))
        })
        .collect();
    // The files are ordered by when they were written, which tells no time of its own.
    kept.sort_by_key(|(written, ..)| *written);
    let over = kept.len().saturating_sub(WATCHED);
    kept.into_iter()
        .skip(over)
        .map(|(_, name, call)| (name, call))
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

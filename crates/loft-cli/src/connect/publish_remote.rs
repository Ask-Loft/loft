//! The publish of a connected document, through its remote: `loft publish` confirms each copy
//! of another document's Interface at that document's remote, asks for the remote's head, takes
//! the base the lock names from the head, the history or the remote, sends the change from it as
//! a delta under a retry key, and applies the labels, files and lock the remote returns once the
//! roots it recomputes agree with that lock. The publisher never runs here as the document's
//! remote.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::path::Path;

use loftspec::canonical::{Digest, canonical_bytes};
use loftspec::change::publish::{Lock, ReadTree, Unverified, verify};
use loftspec::codec::Files;
use loftspec::model::document::Document;
use loftspec::paths::{LABELS, SpecPath};
use loftspec_store::FileStore;
use serde_json::{Value, json};

use crate::connect::interface;
use crate::connect::remote::head::{self, Head};
use crate::connect::remote::visibility::Visibility;
use crate::connect::remote::{self, Client, RemoteError, files, history, sha256_hex};
use crate::escaped::{self, Escaped};

/// What a connected document is, as every refusal to publish one names it.
pub const CONNECTED: &str = "the document is connected: a connected document is published only \
                             through its remote, and its labels come from its remote";

/// What a connected publish came to.
pub enum Outcome {
    /// The remote published the change, or replayed a publish it had made: its lock and the
    /// labels it gave, each with its key.
    Published {
        lock: Lock,
        labels: Vec<(String, String)>,
    },
    /// There was nothing to publish: the head's lock.
    Unchanged(Lock),
}

/// Publishes the tree under `root`, whose files are `files`, whose document is `document` and
/// whose state root is `state_root`, through its remote.
///
/// # Errors
///
/// A copy of another document's Interface is not the one its remote published, a remote cannot
/// be reached or refuses, the base cannot be found, or the returned lock does not agree with the
/// tree it returns.
pub fn publish(
    root: &Path,
    store: &FileStore,
    files: Files,
    document: &Document,
    state_root: &Digest,
    previous: Option<&Lock>,
) -> Result<Outcome, String> {
    let key = &document.id.key().to_string();
    // Before the other documents' remotes are asked, so that what names this document's remote
    // is refused before any connection.
    remote::nameable(document.remote.as_deref(), key).map_err(through)?;
    interface::confirm(document)?;
    let client = remote::connected(document.remote.as_deref(), key).map_err(through)?;
    let head::Answered { head, visibility } = head::fetch(&client, key).map_err(through)?;
    let first = head.is_null();
    let base = Head::of_lock(previous);
    let at_head = Head::read(&head).unwrap_or_else(Head::none) == base;
    if let Some(lock) = previous
        && at_head
        && lock.state_root == *state_root
    {
        return Ok(Outcome::Unchanged(lock.clone()));
    }
    let base_files = match previous {
        None => BTreeMap::new(),
        Some(_) if at_head => pairs(&head["files"], "path", "sha256")
            .map(|(path, digest)| (path.to_owned(), digest.to_owned()))
            .collect(),
        Some(lock) => match history_digests(root, lock) {
            Some(digests) => digests,
            None => state_digests(&client, lock).map_err(|error| match error {
                RemoteError::StateNotHeld { .. } => {
                    through(format!("{error}: `loft pull` brings the tree to the head"))
                }
                error => through(error),
            })?,
        },
    };
    let mut body = delta(&files, &base_files);
    let retry = retry_key(key, base.state_root.as_deref(), &body);
    body["documentKey"] = json!(key);
    body["base"] = base.json();
    body["retryKey"] = json!(retry);
    Visibility::say(visibility.filter(|_| first));
    let answer = client
        .post("publish", &body)
        .map_err(|error| refused(&error, &base))?;
    applied(store, files, &answer, previous, &base)
}

/// A remote's error as the error that stops the publish.
fn through(error: impl Display) -> String {
    format!("{error}; {CONNECTED}")
}

/// The text members `a` and `b` of each object of `list` that has both.
fn pairs<'a>(
    list: &'a Value,
    a: &'a str,
    b: &'a str,
) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(move |item| Some((item[a].as_str()?, item[b].as_str()?)))
}

/// The digest of each file of the state `lock` names, as the earliest commit that holds its
/// publish sequence holds it; none where no commit of the history holds that state, or its files
/// do not verify against its lock.
fn history_digests(root: &Path, lock: &Lock) -> Option<BTreeMap<String, String>> {
    let state = history::earliest(root)
        .ok()?
        .remove(&lock.publish_sequence.get())?;
    (state.lock.state_root == lock.state_root && state.verifies()).then(|| {
        state
            .files
            .iter()
            .map(|(path, bytes)| (format!("spec/{}", path.as_str()), sha256_hex(bytes)))
            .collect()
    })
}

/// The digest of each file of the state `lock` names, as the remote gives it.
fn state_digests(client: &Client, lock: &Lock) -> Result<BTreeMap<String, String>, RemoteError> {
    let sequence = lock.publish_sequence.get();
    let missing = || RemoteError::StateNotHeld {
        sequence,
        state_root: lock.state_root.to_string(),
    };
    let state = client.get(&format!("states/{sequence}")).map_err(|error| {
        match error.refusal("not_found") {
            Some(_) => missing(),
            None => error,
        }
    })?;
    if state["lock"]["stateRoot"] != lock.state_root.to_string() {
        return Err(missing());
    }
    Ok(pairs(&state["files"], "path", "text")
        .map(|(path, text)| (path.to_owned(), sha256_hex(text.as_bytes())))
        .collect())
}

/// The change from `base` to `files`, `spec/labels.yaml` left out: each file added or changed
/// with its text, in path order, and each file under `spec/` removed by its path.
fn delta(files: &Files, base: &BTreeMap<String, String>) -> Value {
    let labels = format!("spec/{LABELS}");
    let mut added = Vec::new();
    let mut changed = Vec::new();
    for (path, bytes) in files {
        let path = format!("spec/{}", path.as_str());
        if path == labels {
            continue;
        }
        let text = String::from_utf8_lossy(bytes);
        match base.get(&path) {
            None => added.push(json!({ "path": path, "text": text })),
            Some(digest) if *digest != sha256_hex(bytes) => {
                changed.push(json!({ "path": path, "text": text }));
            }
            Some(_) => {}
        }
    }
    let removed: Vec<&String> = base
        .keys()
        .filter(|path| **path != labels)
        .filter(|path| {
            path.strip_prefix("spec/")
                .is_some_and(|under| !files.contains_key(&SpecPath::new(under)))
        })
        .collect();
    json!({ "added": added, "changed": changed, "removed": removed })
}

/// The retry key of a publish: the SHA-256 digest of the RFC 8785 canonical JSON of the document
/// key, the base's state root and the delta.
fn retry_key(key: &str, base_root: Option<&str>, delta: &Value) -> String {
    sha256_hex(&canonical_bytes(&(key, base_root, delta)))
}

/// A refusal of the publish, as the error that stops it. A conflict is read by the head it
/// names, by publish sequence and state root alone. What the remote gave is written escaped.
fn refused(error: &RemoteError, base: &Head) -> String {
    let RemoteError::Refused { refusal, .. } = error else {
        return through(error);
    };
    match refusal.known() {
        Some("conflict") if Head::read(&refusal.problem["head"]).as_ref() != Some(base) => {
            let head = &refusal.problem["head"];
            let sequence = escaped::value(&head["publishSequence"]);
            format!(
                "the remote's head is at publish sequence {sequence}, state root {}: `loft pull` \
                 brings the tree to the head",
                Escaped(head["stateRoot"].as_str().unwrap_or("none"))
            )
        }
        Some("invalid_request") => {
            let paths: Vec<&str> = refusal.problem["paths"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if paths.is_empty() {
                error.to_string()
            } else {
                format!("{error}: {}", Escaped(&paths.join(", ")))
            }
        }
        _ => error.to_string(),
    }
}

/// The remote's answer applied: nothing for `unchanged`, or for a replay of one, whose lock is
/// the base itself; otherwise the returned files over the tree, whose roots must agree with the
/// returned lock, written with the lock in one save, unless `loft.lock.json` already holds that
/// lock.
fn applied(
    store: &FileStore,
    mut tree: Files,
    answer: &Value,
    previous: Option<&Lock>,
    base: &Head,
) -> Result<Outcome, String> {
    let lock = Lock::read(answer["lock"].to_string().as_bytes()).map_err(|error| {
        format!(
            "the remote returned a lock that does not read: {}",
            Escaped(&error.to_string())
        )
    })?;
    if answer["outcome"] == "unchanged" || Head::of_lock(Some(&lock)) == *base {
        return Ok(Outcome::Unchanged(lock));
    }
    let returned = files::read(&answer["files"], "returned")?;
    tree.extend(returned.clone());
    let read = ReadTree::read(&tree)
        .map_err(|_| "the files the remote returned do not read with the tree".to_owned())?;
    verify(&read, &lock).map_err(|unverified| match unverified {
        Unverified::Mismatch { root, lock, tree } => {
            format!("the {root} the remote returned is {lock}, but the tree it returns has {tree}")
        }
        Unverified::Invalid(_) => "the tree the remote returns does not validate".to_owned(),
    })?;
    if previous != Some(&lock) {
        store
            .publish(returned, &lock)
            .map_err(|error| error.to_string())?;
    }
    let labels = pairs(&answer["labels"], "key", "label")
        .map(|(key, label)| (key.to_owned(), label.to_owned()))
        .collect();
    Ok(Outcome::Published { lock, labels })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::refused;
    use crate::connect::remote::head::Head;
    use crate::connect::remote::{Refusal, RemoteError};
    use crate::escaped::shown;

    fn refusal(problem: Value) -> RemoteError {
        RemoteError::Refused {
            address: "https://remote.example/documents/one".to_owned(),
            refusal: Refusal {
                status: 409,
                problem,
            },
        }
    }

    #[test]
    fn a_refused_publish_names_the_head_and_the_paths_the_remote_gave_escaped() {
        for (problem, said) in [
            (
                json!({ "code": "conflict",
                    "head": { "publishSequence": 2, "stateRoot": "ab\u{1b}[0m" } }),
                "publish sequence 2, state root ab\\u{1b}[0m:",
            ),
            (
                json!({ "code": "conflict",
                    "head": { "publishSequence": "\u{9b}2", "stateRoot": "ab" } }),
                "publish sequence \"\\u{9b}2\", state root ab:",
            ),
            (
                json!({ "code": "conflict",
                    "head": { "publishSequence": "\u{1b}2\\", "stateRoot": "ab" } }),
                "publish sequence \"\\u{1b}2\\\\\", state root ab:",
            ),
            (
                json!({ "code": "invalid_request", "paths": ["spec/\u{1b}[0m\u{202e}.yaml"] }),
                ": spec/\\u{1b}[0m\\u{202e}.yaml",
            ),
        ] {
            let message = refused(&refusal(problem), &Head::none());
            assert!(message.contains(said), "{message:?}");
            assert!(shown(&message), "{message:?}");
        }
    }
}

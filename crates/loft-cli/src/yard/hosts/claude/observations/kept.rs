//! What the relay keeps of each session's observations, in
//! `~/.yard/claude/observed/<session>.json`, so that a batch the mod sends again comes to the
//! same events, in the same order, under the same ids and with the same payloads.
//!
//! The mod sends one batch at a time, and a batch again until it hears that the relay took it. So
//! of a session's observations only those of its last batch may still be sent again, however long
//! after: a file is reduced to them a day after it was last written, and only the files of the
//! [`SESSIONS`] sessions written last are kept.

use std::collections::HashSet;
use std::fs;
use std::mem;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::store::{OBSERVED, Store};
use super::batch::Item;
use crate::yard::hosts::translator::{Activity, Prepared};

/// The most observations of a session kept, more than a batch holds.
const KEPT: usize = 1024;

/// How long after its last write a session's file holds more than its last batch.
const DAY: Duration = Duration::from_hours(24);

/// The most sessions whose observations are kept.
const SESSIONS: usize = 256;

/// What the relay keeps of a session's observations.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// Whether the session used Loft since it last started, so that what it does since is
    /// relayed wherever it moves.
    admitted: bool,
    activity: Activity,
    /// What each observation came to, oldest first.
    translated: Vec<Translation>,
    /// How many of the newest of them the session's last batch held, or came after its first.
    latest: usize,
    /// The observations dropped before ones that came to no event, which the next event says.
    dropped: u64,
    /// The model requests among them.
    dropped_requests: u64,
}

/// The events an observation came to.
#[derive(Serialize, Deserialize)]
struct Translation {
    id: String,
    /// The digest of the observation as it was sent.
    digest: String,
    events: Vec<Value>,
}

impl Kept {
    pub const fn admitted(&self) -> bool {
        self.admitted
    }

    /// Takes the session as one that uses Loft, until it ends or starts again.
    pub const fn admit(&mut self) {
        self.admitted = true;
    }

    /// Ends what the session was admitted to.
    const fn dismiss(&mut self) {
        self.admitted = false;
    }

    pub const fn activity(&self) -> &Activity {
        &self.activity
    }

    /// Whether `item` came to events before.
    pub fn knows(&self, item: &Item) -> bool {
        self.of(item).is_some()
    }

    /// Whether another observation than `item` came to events under its id.
    pub fn differs(&self, item: &Item) -> bool {
        self.of(item)
            .is_some_and(|kept| kept.digest != item.digest())
    }

    fn of(&self, item: &Item) -> Option<&Translation> {
        self.translated.iter().find(|kept| kept.id == item.id())
    }

    /// The events `item` comes to: those kept for it, else what `prepared` translates to, each
    /// taking the observation's id, kept for it.
    pub fn events(
        &mut self,
        item: &Item,
        prepared: Option<Prepared>,
    ) -> Result<Vec<Value>, String> {
        if let Some(kept) = self.of(item) {
            return Ok(kept.events.clone());
        }
        let prepared = prepared.ok_or("what was kept of an observation is gone")?;
        let translated = prepared
            .translate(&mut self.activity)
            .map_err(crate::yard::failure::Failure::message)?;
        let mut events = translated.events;
        let (dropped, requests) = item.dropped();
        self.dropped = self.dropped.saturating_add(dropped);
        self.dropped_requests = self.dropped_requests.saturating_add(requests);
        for (place, event) in events.iter_mut().enumerate() {
            event["eventId"] = json!(if place == 0 {
                item.id().to_owned()
            } else {
                format!("{}.{place}", item.id())
            });
        }
        if let Some(first) = events.first_mut().filter(|_| self.dropped > 0) {
            first["dropped"] = json!(mem::take(&mut self.dropped));
            first["droppedRequests"] = json!(mem::take(&mut self.dropped_requests));
        }
        self.translated.push(Translation {
            id: item.id().to_owned(),
            digest: item.digest().to_owned(),
            events: events.clone(),
        });
        Ok(events)
    }

    /// Marks the observations `ids` as the session's last batch, and forgets the oldest past
    /// [`KEPT`].
    pub fn batched(&mut self, ids: &HashSet<&str>) {
        let over = self.translated.len().saturating_sub(KEPT);
        self.translated.drain(..over);
        let first = self
            .translated
            .iter()
            .position(|kept| ids.contains(kept.id.as_str()));
        self.latest = first.map_or(0, |first| self.translated.len() - first);
    }

    /// Forgets every observation but the last batch's; whether any is left.
    fn settle(&mut self) -> bool {
        let over = self.translated.len().saturating_sub(self.latest);
        self.translated.drain(..over);
        !self.translated.is_empty()
    }
}

/// Ends what `session` was admitted to, as it ends or starts again under its id: it is served on
/// from where it then works. What may be sent again of it stays.
pub fn release(store: &Store, session: &str) {
    let path = store.of_session(OBSERVED, session);
    if path.is_file() {
        let _ = store.change(&path, Kept::dismiss);
    }
}

/// Reduces the files last written a day or more before the newest to what may still be sent
/// again, and removes those that hold nothing of it and those past [`SESSIONS`]. The files are
/// compared by when they were written, which reads no clock.
pub fn prune(store: &Store) {
    let Ok(entries) = fs::read_dir(store.path(OBSERVED)) else {
        return;
    };
    let mut files: Vec<(_, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    files.sort_by(|one, other| other.cmp(one));
    let Some(newest) = files.first().map(|(written, _)| *written) else {
        return;
    };
    for (place, (written, path)) in files.iter().enumerate() {
        let old = newest.duration_since(*written).is_ok_and(|age| age >= DAY);
        let needed = place < SESSIONS
            && (!old || store.change(path, Kept::settle).is_ok_and(|needed| needed));
        if !needed {
            let _ = store.locked(|| fs::remove_file(path));
        }
    }
}

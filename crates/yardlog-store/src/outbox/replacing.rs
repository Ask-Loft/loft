//! The versions of a session's file that a newer one replaces: Yard Server reads the file as its
//! newest version alone, so each earlier one that still waits is removed once the newer one is in
//! the outbox.

use yardlog::codec::connected::batch::SessionFileOf;
use yardlog::record::keys::VersionKey;

use super::{Outbox, key_of, listed};

/// A version of a session's file that is in the outbox and replaces an earlier one.
pub(crate) struct Replacing {
    pub(crate) key: VersionKey,
    pub(crate) of: SessionFileOf,
    /// The least key the version replaced may have, where it is known.
    pub(crate) since: Option<VersionKey>,
}

impl Outbox {
    /// Removes each entry for this outbox's address of an earlier version of a file that one of
    /// `newer` is of. It reads the files from the newest back, to the least key a version replaced
    /// may have and to the oldest where one is not known, since a backfill may have left thousands
    /// before it. An entry that is gone, does not read or cannot be removed is passed over: sent
    /// after all, it changes nothing Yard Server shows.
    pub(crate) fn give_way(&self, newer: &[Replacing]) {
        // No known least key comes before every known one.
        let Some(since) = newer.iter().map(|version| version.since).min() else {
            return;
        };
        let since = since.map(|key| key.to_string()).unwrap_or_default();
        let names = listed(&self.dir).unwrap_or_default();
        let reached = |name: &&String| key_of(name) >= since.as_str();
        for name in names.iter().rev().take_while(reached) {
            let Some(entry) = self.entry(name) else {
                continue;
            };
            let replaced = SessionFileOf::read(&entry.record).is_some_and(|of| {
                let mut newer = newer.iter();
                newer.any(|version| version.of == of && entry.key < version.key.to_string())
            });
            if replaced {
                let _ = self.remove(&[entry]);
            }
        }
    }
}

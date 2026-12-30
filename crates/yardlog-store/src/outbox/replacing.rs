//! The versions of a session's file that a newer one replaces: Yard Server reads the file as its
//! newest version alone, so each earlier one that still waits is removed once the newer one is in
//! the outbox.

use yardlog::codec::connected::batch::SessionFileOf;
use yardlog::record::keys::VersionKey;

use super::{Outbox, files, key_of, may_be_entry};

impl Outbox {
    /// Removes each entry for this outbox's address of a version of the file `of` before `newer`,
    /// which is in the outbox. It reads the files from `since` on, the least key the version
    /// replaced may have, and from the oldest where it is not known, since a backfill may have left
    /// thousands before it. An entry that is gone, does not read or cannot be removed is passed
    /// over: sent after all, it changes nothing Yard Server shows.
    pub(crate) fn give_way(
        &self,
        of: &SessionFileOf,
        newer: VersionKey,
        since: Option<VersionKey>,
    ) {
        let since = since.map(|key| key.to_string()).unwrap_or_default();
        let newer = newer.to_string();
        let earlier = |name: &str| {
            may_be_entry(name) && (since.as_str()..newer.as_str()).contains(&key_of(name))
        };
        for name in files(&self.dir, earlier).unwrap_or_default() {
            let Some(entry) = self.entry(&name) else {
                continue;
            };
            if SessionFileOf::read(&entry.record).as_ref() == Some(of) {
                let _ = self.remove(&[entry]);
            }
        }
    }
}

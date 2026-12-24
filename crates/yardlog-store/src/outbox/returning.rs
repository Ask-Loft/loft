//! Taking back what Yard Server refused, as `loft yard backfill` does: each entry of `dead/` for
//! the outbox's address goes back into the outbox, whichever Yard Log it is of, and the next run
//! of the sending tries it again.

use loft_ports::sync::{read_if_present, remove_if_present, replace_all_synced};
use yardlog::codec::connected::entry::Read;

use super::{DEAD, Outbox, REASON, listed, move_file, read};
use crate::YardStoreError;

impl Outbox {
    /// Takes each entry for this outbox's address out of `dead/`, with the reason beside it, and
    /// gives how many once each is on the disk. An entry goes back into the outbox, unless one for
    /// this address waits there under its name: that one was put later and stays, and the one of
    /// `dead/` is removed. One whose version waits for another address or in a newer format stays
    /// in `dead/`, as does every other file there. An entry gone meanwhile, taken by another run,
    /// does not count.
    ///
    /// # Errors
    ///
    /// `dead/` cannot be listed, a file cannot be read, moved or removed, or the outbox cannot be
    /// synced: the entries taken back before it stay so.
    pub fn take_back(&self) -> Result<usize, YardStoreError> {
        let dead = self.dir.join(DEAD);
        let mut taken = 0;
        for name in listed(&dead)? {
            let from = dead.join(&name);
            let Some(held) = read_if_present(&from)? else {
                continue;
            };
            if !self.is_ours(&read(&name, &held)) {
                continue;
            }
            let to = self.dir.join(&name);
            let waiting = read_if_present(&to)?;
            let waits = match waiting.as_deref().map(|bytes| read(&name, bytes)) {
                None | Some(Read::Foreign) => false,
                Some(entry) if self.is_ours(&entry) => true,
                Some(_) => continue,
            };
            // The reason first: once the entry is back, a run of the sending may move it aside
            // again, with a new reason that must stay.
            remove_if_present(&dead.join(format!("{name}.{REASON}")))?;
            if waits {
                remove_if_present(&from)?;
                taken += 1;
            } else {
                taken += usize::from(move_file(&from, &to)?);
            }
        }
        if taken > 0 {
            // With no file to write, this syncs the folder the entries were moved into.
            replace_all_synced::<YardStoreError>(&self.dir, [])?;
        }
        Ok(taken)
    }

    /// Whether `read` is an entry for this outbox's address.
    fn is_ours(&self, read: &Read<'_>) -> bool {
        matches!(read, Read::Entry { endpoint, .. } if *endpoint == self.endpoint)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use loft_ports::sync::replace_synced;

    use super::move_file;

    #[test]
    fn a_file_gone_meanwhile_is_not_moved_and_one_that_cannot_be_moved_is_an_error() {
        let dir = std::env::temp_dir().join(format!("loft-outbox-move-{}", std::process::id()));
        let (file, folder) = (dir.join("file"), dir.join("folder"));
        fs::create_dir_all(&folder).unwrap();
        replace_synced(&file, b"x", false).unwrap();
        let gone = move_file(&dir.join("gone"), &dir.join("to")).unwrap();
        // No file replaces a directory.
        let refused = move_file(&file, &folder).is_err();
        let moved = move_file(&file, &dir.join("to")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!((gone, refused, moved), (false, true, true));
    }
}

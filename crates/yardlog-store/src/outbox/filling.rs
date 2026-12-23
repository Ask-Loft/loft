//! Putting many versions into the outbox at once, as `loft yard backfill` does: each is held to
//! what lies under its key first, and the disk is synced once, after the last.

use std::fs;

use loft_ports::io_error;
use loft_ports::sync::{read_if_present, replace_all_synced};
use yardlog::codec::connected::entry::{self, Read};
use yardlog::record::keys::VersionKey;

use super::{Outbox, file_of, read};
use crate::YardStoreError;

/// What a version is of, by what a person knows it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A block or a stage, by its id.
    Block(String),
    /// A file, by its name in Yard Log's folder; the passport's is the root's.
    File(String),
}

/// A version to put into the outbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub key: VersionKey,
    pub of: Source,
    /// The record of a batch of versions that the entry holds, as JSON text.
    pub record: String,
}

/// Something that did not go into the outbox, and why, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub of: Source,
    pub reason: String,
}

/// What putting many versions came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filled {
    /// How many of the versions the outbox holds an entry of, those it held already with them.
    pub put: usize,
    pub left_out: Vec<LeftOut>,
}

impl Outbox {
    /// Puts an entry for each of `versions`, and gives what came of it once each entry it counts is
    /// on the disk. An entry that this address has with the same record stays, and one with another
    /// record, as an older `loft` wrote it, is replaced, as is a file that is no entry. An entry
    /// for another address, or of a newer format, stays as it is and leaves the version out.
    ///
    /// # Errors
    ///
    /// The outbox cannot be made or synced, or an entry cannot be read or written: the entries put
    /// before it stay.
    pub fn put_all(&self, versions: &[Version]) -> Result<Filled, YardStoreError> {
        if versions.is_empty() {
            return Ok(Filled::default());
        }
        fs::create_dir_all(&self.dir).map_err(io_error(&self.dir))?;
        let mut left_out = Vec::new();
        let files = versions.iter().filter_map(|version| {
            let name = file_of(&version.key.to_string());
            match self.under(&name, version) {
                Ok(Under::Same) => None,
                Ok(Under::Kept(reason)) => {
                    let of = version.of.clone();
                    left_out.push(LeftOut { of, reason });
                    None
                }
                Ok(Under::Free) => {
                    let text = entry::write(&self.endpoint, &version.record);
                    Some(Ok((name, text.into_bytes())))
                }
                Err(error) => Some(Err(error)),
            }
        });
        // Also where no entry is written now: a run cut short may have left some unsynced.
        replace_all_synced(&self.dir, files)?;
        Ok(Filled {
            put: versions.len() - left_out.len(),
            left_out,
        })
    }

    /// What lies in the outbox under `name`, the file's name of the entry of `version`.
    fn under(&self, name: &str, version: &Version) -> Result<Under, YardStoreError> {
        let Some(held) = read_if_present(&self.dir.join(name))? else {
            return Ok(Under::Free);
        };
        Ok(match read(name, &held) {
            Read::Entry { endpoint, .. } if endpoint != self.endpoint => {
                Under::Kept(format!("an entry of it waits for {endpoint}"))
            }
            Read::Newer => Under::Kept("its entry is of a newer format".to_owned()),
            Read::Entry { record, .. } if record == version.record => Under::Same,
            Read::Entry { .. } | Read::Foreign => Under::Free,
        })
    }
}

/// What lies in the outbox where a version's entry goes.
enum Under {
    /// Nothing, or what the entry replaces.
    Free,
    /// The entry itself.
    Same,
    /// An entry that stays, and why the version is left out for it.
    Kept(String),
}

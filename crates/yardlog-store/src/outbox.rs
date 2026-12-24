//! The outbox, `~/.yard/outbox/`: a transactional outbox of the versions that wait to go to Yard
//! Server. The write that seals a version puts an entry for it there, `<version key>.json`, which
//! stays until it is sent or, for a session's file, until the file's next version is there. It holds
//! the address of the Yard Server it is for and the version's record of a batch of versions, ready
//! to be sent as it is. One outbox serves every tree and every Yard Server on the machine; each is
//! read for one address alone, oldest version first, with no git, no lock of Yard Log and no
//! worktree. A file that is not an entry is moved into `dead/`, as is an entry Yard Server refused,
//! each beside a `.reason` file that says why; the sending reads neither there, and a backfill takes
//! the refused entries back. An entry of a newer format is left for a newer `loft`.

mod filling;
mod replacing;
mod returning;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use loft_ports::io_error;
use loft_ports::sync::{read_if_present, remove_if_present, replace_synced};
use yardlog::codec::connected::entry::{self, Read};
use yardlog::record::keys::VersionKey;

use crate::YardStoreError;

pub use filling::{Filled, LeftOut, Source, Version};
pub(crate) use replacing::Replacing;
pub use yardlog::codec::connected::entry::FORMAT;

/// Where the files that cannot be sent are moved, inside the outbox.
pub const DEAD: &str = "dead";

/// The extension of the file beside each file of `dead/` that holds why it was moved there.
const REASON: &str = "reason";

/// The reason of a file moved into `dead/` because it is not an entry.
pub const NOT_AN_ENTRY: &str = "not-an-entry";

/// What waits in the outbox, read without moving a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Survey {
    /// The version keys of the entries for each address, in their order.
    pub waiting: BTreeMap<String, Vec<String>>,
    /// The entries of a newer format, whatever their address.
    pub newer: usize,
}

/// The outbox of one Yard Server's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbox {
    dir: PathBuf,
    endpoint: String,
}

/// An entry taken from the outbox: its version's key and its record, as the entry holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: String,
    pub record: String,
}

/// What a take found in the outbox for its address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    /// The oldest entries, at most as many as were asked for.
    pub entries: Vec<Entry>,
    /// The files moved into `dead/`.
    pub dead: usize,
}

/// `address` as the outbox names it: a trailing `/` is no part of it, so `https://y` and
/// `https://y/` share their entries.
#[must_use]
pub fn bare(address: &str) -> &str {
    address.trim_end_matches('/')
}

impl Outbox {
    /// The outbox in `dir` of the Yard Server at `endpoint`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>, endpoint: &str) -> Self {
        Self {
            dir: dir.into(),
            endpoint: bare(endpoint).to_owned(),
        }
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Puts an entry for `key`, holding `record`, through a temporary file renamed into place.
    ///
    /// # Errors
    ///
    /// The outbox or the entry cannot be written.
    pub fn put(&self, key: VersionKey, record: &str) -> Result<(), YardStoreError> {
        fs::create_dir_all(&self.dir).map_err(io_error(&self.dir))?;
        let (name, bytes) = self.file(key, record);
        Ok(replace_synced(&self.dir.join(name), &bytes, false)?)
    }

    /// The name and the bytes of the file of the entry for `key`, holding `record`.
    fn file(&self, key: VersionKey, record: &str) -> (String, Vec<u8>) {
        let text = entry::write(&self.endpoint, record);
        (file_of(&key.to_string()), text.into_bytes())
    }

    /// The oldest entries for this outbox's address, in the order of their version keys, at
    /// most `most` of them and at most `most_bytes` of entry files in all, and at least one: an
    /// entry that would bring them over `most_bytes` waits for the next take, unless it is the
    /// first. It reads no file once no entry fits. The files that are not entries are moved into
    /// `dead/` on the way, and a file that cannot be read, or moved, is passed over, so that one
    /// file never holds up the rest.
    ///
    /// # Errors
    ///
    /// The outbox cannot be listed.
    pub fn take(&self, most: usize, most_bytes: u64) -> Result<Taken, YardStoreError> {
        self.take_after(most, most_bytes, &BTreeSet::new())
    }

    /// As [`Outbox::take`], passing over the entries whose keys `passed` holds, as a run passes
    /// over the entries it has taken once, whatever became of them: they are not read again.
    ///
    /// # Errors
    ///
    /// The outbox cannot be listed.
    pub fn take_after(
        &self,
        most: usize,
        most_bytes: u64,
        passed: &BTreeSet<String>,
    ) -> Result<Taken, YardStoreError> {
        Ok(self.take_listed(listed(&self.dir)?, most, most_bytes, passed))
    }

    /// [`Self::take_after`] of the files a listing of the outbox named, some of which may be gone
    /// since.
    fn take_listed(
        &self,
        listing: Vec<String>,
        most: usize,
        most_bytes: u64,
        passed: &BTreeSet<String>,
    ) -> Taken {
        let mut taken = Taken::default();
        let mut room = Room {
            most,
            most_bytes,
            bytes: 0,
            full: false,
        };
        for name in listing {
            if room.is_full(taken.entries.len()) {
                break;
            }
            if passed.contains(key_of(&name)) {
                continue;
            }
            let path = self.dir.join(&name);
            // Gone since the listing, sent or moved by another run, or not readable at all.
            let Ok(Some(text)) = read_if_present(&path) else {
                continue;
            };
            match read(&name, &text) {
                Read::Entry {
                    endpoint,
                    key,
                    record,
                } if endpoint == self.endpoint => {
                    room.take(&mut taken.entries, key, record, text.len() as u64);
                }
                Read::Entry { .. } | Read::Newer => {}
                Read::Foreign => {
                    taken.dead += usize::from(self.bury_file(&name, NOT_AN_ENTRY).unwrap_or(false));
                }
            }
        }
        taken
    }

    /// The entry `places` before the newest for this outbox's address, counted on from the newest
    /// again once the oldest is reached, other than those whose keys `passed` holds: none where no
    /// other waits. It reads the files from the newest back, only until it has found the entry,
    /// and moves nothing.
    ///
    /// # Errors
    ///
    /// The outbox cannot be listed.
    pub fn before_newest(
        &self,
        places: usize,
        passed: &BTreeSet<String>,
    ) -> Result<Option<Entry>, YardStoreError> {
        let mut names = Vec::new();
        for name in listed(&self.dir)?.into_iter().rev() {
            if passed.contains(key_of(&name)) {
                continue;
            }
            let Some(entry) = self.entry(&name) else {
                continue;
            };
            if names.len() == places {
                return Ok(Some(entry));
            }
            names.push(name);
        }
        Ok(places
            .checked_rem(names.len())
            .and_then(|place| self.entry(&names[place])))
    }

    /// The entry for this outbox's address that the file `name` holds, where it holds one.
    fn entry(&self, name: &str) -> Option<Entry> {
        let text = read_if_present(&self.dir.join(name)).ok()??;
        match read(name, &text) {
            Read::Entry {
                endpoint,
                key,
                record,
            } if endpoint == self.endpoint => Some(Entry {
                key,
                record: record.to_owned(),
            }),
            Read::Entry { .. } | Read::Newer | Read::Foreign => None,
        }
    }

    /// The path of `entry`'s file.
    #[must_use]
    pub fn path_of(&self, entry: &Entry) -> PathBuf {
        self.dir.join(file_of(&entry.key))
    }

    /// Moves `entry` into `dead/`, beside a `.reason` file that holds `reason`: whether it was
    /// there to move.
    ///
    /// # Errors
    ///
    /// The entry is there and cannot be moved, or its reason cannot be written.
    pub fn bury(&self, entry: &Entry, reason: &str) -> Result<bool, YardStoreError> {
        self.bury_file(&file_of(&entry.key), reason)
    }

    /// Removes `entries` from the outbox; one already gone is no error.
    ///
    /// # Errors
    ///
    /// An entry is there and cannot be removed.
    pub fn remove(&self, entries: &[Entry]) -> Result<(), YardStoreError> {
        for taken in entries {
            remove_if_present(&self.path_of(taken))?;
        }
        Ok(())
    }

    /// Moves the file `name` into `dead/`, writing its reason beside it first, so that a file
    /// in `dead/` without a reason is one whose move was cut short: whether it was there to move.
    fn bury_file(&self, name: &str, reason: &str) -> Result<bool, YardStoreError> {
        let dead = self.dir.join(DEAD);
        fs::create_dir_all(&dead).map_err(io_error(&dead))?;
        let from = self.dir.join(name);
        if !from.exists() {
            return Ok(false);
        }
        let reason_file = dead.join(format!("{name}.{REASON}"));
        replace_synced(&reason_file, format!("{reason}\n").as_bytes(), false)?;
        let moved = move_file(&from, &dead.join(name))?;
        if !moved {
            // Gone since it was read, moved or removed by another run: its reason goes with it.
            remove_if_present(&reason_file)?;
        }
        Ok(moved)
    }
}

/// Moves the file `from` to `to`, between the outbox and its `dead/`, replacing what lies there:
/// whether it was there to move. `dead/` lies inside the outbox, on the same file system, so a
/// rename moves it.
fn move_file(from: &Path, to: &Path) -> Result<bool, YardStoreError> {
    match fs::rename(from, to).map_err(io_error(from)) {
        Ok(()) => Ok(true),
        Err(_) if !from.exists() => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// The room left in one take: once an entry does not fit, none after it does, so that a batch
/// keeps the order of the keys.
struct Room {
    most: usize,
    most_bytes: u64,
    bytes: u64,
    full: bool,
}

impl Room {
    /// Whether no entry fits after the `taken` ones, so that the take reads no further file.
    fn is_full(&self, taken: usize) -> bool {
        self.full || taken == self.most
    }

    /// Adds the entry of the version `key`, of `size` bytes and holding `record`, to `entries`
    /// where it fits, the room not being full.
    fn take(&mut self, entries: &mut Vec<Entry>, key: String, record: &str, size: u64) {
        self.full = !entries.is_empty() && self.bytes + size > self.most_bytes;
        if !self.full {
            self.bytes += size;
            entries.push(Entry {
                key,
                record: record.to_owned(),
            });
        }
    }
}

/// What the file `name`, holding `bytes`, reads as: an entry is named by its version's key, so one
/// that holds another key is not an entry.
fn read<'a>(name: &str, bytes: &'a [u8]) -> Read<'a> {
    match entry::read(bytes) {
        Read::Entry { key, .. } if key != key_of(name) => Read::Foreign,
        read => read,
    }
}

/// Whether the outbox in `dir` holds no file that may be an entry, by the files' names alone.
///
/// # Errors
///
/// The outbox cannot be listed.
pub fn is_empty(dir: &Path) -> Result<bool, YardStoreError> {
    Ok(names(dir, may_be_entry)?.next().is_none())
}

/// Whether the outbox in `dir` holds an entry for one of `endpoints` that this `loft` reads, other
/// than those whose keys `passed` holds: it reads the files as the directory lists them, passes
/// over those `passed` holds by their names alone, and stops at the first such entry. It moves and
/// writes nothing, so it needs no lock.
///
/// # Errors
///
/// The outbox cannot be listed.
pub fn holds_one(
    dir: &Path,
    endpoints: &BTreeSet<String>,
    passed: &BTreeSet<String>,
) -> Result<bool, YardStoreError> {
    let waits = |name: &str| {
        let text = read_if_present(&dir.join(name)).ok()??;
        match read(name, &text) {
            Read::Entry { endpoint, .. } => Some(endpoints.contains(&endpoint)),
            Read::Newer | Read::Foreign => None,
        }
    };
    Ok(names(dir, may_be_entry)?
        .any(|name| !passed.contains(key_of(&name)) && waits(&name).unwrap_or(false)))
}

/// What waits in the outbox in `dir`, for every address, with no file moved or written.
///
/// # Errors
///
/// The outbox cannot be listed.
pub fn survey(dir: &Path) -> Result<Survey, YardStoreError> {
    let mut survey = Survey::default();
    for name in listed(dir)? {
        let Ok(Some(text)) = read_if_present(&dir.join(&name)) else {
            continue;
        };
        match read(&name, &text) {
            Read::Entry { endpoint, .. } => survey
                .waiting
                .entry(endpoint.clone())
                .or_default()
                .push(key_of(&name).to_owned()),
            Read::Newer => survey.newer += 1,
            Read::Foreign => {}
        }
    }
    Ok(survey)
}

/// A file of `dead/`, with the reason kept beside it, where one is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dead {
    pub file: String,
    pub reason: Option<String>,
}

/// The files of `dead/` in the outbox in `dir`, in the order of their names, each with the reason
/// kept beside it, where one is; a `.reason` file is not listed, nor one without its file.
///
/// # Errors
///
/// `dead/` is there and cannot be listed.
pub fn dead(dir: &Path) -> Result<Vec<Dead>, YardStoreError> {
    let dead = dir.join(DEAD);
    let suffix = format!(".{REASON}");
    Ok(files(&dead, |name| !name.ends_with(&suffix))?
        .into_iter()
        .map(|file| {
            let reason = fs::read_to_string(dead.join(format!("{file}{suffix}")))
                .ok()
                .and_then(|text| text.lines().next().map(str::to_owned))
                .filter(|reason| !reason.is_empty());
            Dead { file, reason }
        })
        .collect())
}

/// The version key an entry file is named by.
fn key_of(name: &str) -> &str {
    name.strip_suffix(".json").unwrap_or(name)
}

/// The name of the entry file of the version `key`.
fn file_of(key: &str) -> String {
    format!("{key}.json")
}

/// Whether a file of the name `name` may be an entry: one that ends in `.json`.
fn may_be_entry(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "json")
}

/// The files in `dir` that may be entries, in the order of their names.
fn listed(dir: &Path) -> Result<Vec<String>, YardStoreError> {
    files(dir, may_be_entry)
}

/// [`names`], in order.
fn files(dir: &Path, keep: impl Fn(&str) -> bool) -> Result<Vec<String>, YardStoreError> {
    let mut names: Vec<String> = names(dir, keep)?.collect();
    names.sort();
    Ok(names)
}

/// The names of the files in `dir` that `keep` keeps, as the directory lists them; a temporary
/// file, whose name starts with `.`, never; none where `dir` is not there.
fn names(
    dir: &Path,
    keep: impl Fn(&str) -> bool,
) -> Result<impl Iterator<Item = String>, YardStoreError> {
    let listing = match fs::read_dir(dir) {
        Ok(listing) => Some(listing),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(io_error(dir)(error).into()),
    };
    let entries = listing.into_iter().flatten().filter_map(Result::ok);
    Ok(entries.filter_map(move |entry| {
        entry.file_type().ok().filter(fs::FileType::is_file)?;
        let name = entry.file_name().into_string().ok()?;
        (keep(&name) && !name.starts_with('.')).then_some(name)
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;

    use yardlog::record::keys::VersionKey;

    use super::Outbox;

    #[test]
    fn an_entry_gone_since_the_listing_is_passed_over_and_the_batch_goes_on_without_it() {
        let dir = std::env::temp_dir().join(format!("loft-outbox-gone-{}", std::process::id()));
        let outbox = Outbox::new(&dir, "http://127.0.0.1:7420");
        let record = |key: VersionKey| format!(r#"{{"version":{{"key":"{key}"}}}}"#);
        let keys = [VersionKey::mint(), VersionKey::mint(), VersionKey::mint()];
        outbox.put(keys[0], &record(keys[0])).unwrap();
        outbox.put(keys[2], &record(keys[2])).unwrap();
        // The listing named the second entry too, which another run sent before it was read.
        let mut listed: Vec<String> = keys.iter().map(|key| format!("{key}.json")).collect();
        listed.sort();
        let mut expected: Vec<String> =
            [keys[0], keys[2]].iter().map(ToString::to_string).collect();
        expected.sort();
        let taken = outbox.take_listed(listed, 16, 1 << 20, &BTreeSet::new());
        fs::remove_dir_all(&dir).unwrap();
        let sent: Vec<String> = taken.entries.into_iter().map(|entry| entry.key).collect();
        assert_eq!(sent, expected);
        assert_eq!(taken.dead, 0);
    }
}

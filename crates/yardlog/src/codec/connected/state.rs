//! The version of a state: a session's file, `git.yaml` and Yard Log's passport hold no key of a
//! version, since a write mints one for each version of them it sends. What puts a state into the
//! outbox after the write that made it makes the key from what the state says, so one state gives
//! one key on every machine, and a later state a greater one.

use sha2::{Digest as _, Sha256};

use super::batch::{Unkeyed, git_fields, passport, root_fields, session_fields};
use crate::actor::act::Time;
use crate::codec::{FileError, parse, position, session};
use crate::log::Root;
use crate::record::keys::{Key, VersionKey, YardLogKey};

/// The most the 12 bits after a key's time hold.
const MOST: u16 = 4095;

/// The version of a state: the key it gives, and its record as JSON text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stated {
    pub key: VersionKey,
    pub record: String,
}

impl Stated {
    /// The version whose record is `record`, of the time `seconds` since the Unix epoch and the
    /// number `number`, that of the file's format or the revision of Yard Log's root.
    fn new(seconds: u64, number: u64, record: &Unkeyed) -> Self {
        let mut first = [0; 8];
        first.copy_from_slice(&Sha256::digest(record.text(None))[..8]);
        let first = u64::from_be_bytes(first);
        let number = u16::try_from(number).map_or(MOST, |number| number.min(MOST));
        let key = Key::of_parts(seconds * 1000, number, first >> 2);
        let key = VersionKey::new(key);
        Self {
            key,
            record: record.text(Some(key)),
        }
    }
}

/// The version of the state `file` of session `session`'s file of the kind `kind`, `activity` or
/// `tokens`, in the Yard Log `yard_log`.
///
/// # Errors
///
/// The file does not read as a mapping, holds no `lastEnded` that reads, or names a format that is
/// not `yardtokens/<n>`.
pub fn of_session(
    yard_log: YardLogKey,
    session: &str,
    kind: &str,
    file: &[u8],
) -> Result<Stated, FileError> {
    let name = format!("{kind}/{session}.yaml");
    let node = parse(&name, file)?;
    let (ended, format) = session::state(&node).map_err(|error| FileError { file: name, error })?;
    let record = session_fields(yard_log, session, kind, &node);
    let number = u64::from(format.number());
    Ok(Stated::new(ended.unix_seconds(), number, &record))
}

/// The least key a version of the state `file` of a session's file may have: that of the time its
/// last event ended, since a write mints its key after the event and [`of_session`] makes one of
/// that very time. `None` where the file does not read or does not say when that was.
#[must_use]
pub fn least_key_of_session(file: &[u8]) -> Option<VersionKey> {
    let ended = session::last_ended("a session's file", file).ok()??;
    let key = Key::of_parts(ended.unix_seconds() * 1000, 0, 0);
    Some(VersionKey::new(key))
}

/// The version of the state `file` of the `git.yaml` of the Yard Log `yard_log`.
///
/// # Errors
///
/// As [`position::saved_at`].
pub fn of_git(yard_log: YardLogKey, file: &[u8]) -> Result<Stated, FileError> {
    let node = parse(position::FILE, file)?;
    Ok(Stated::new(
        position::saved_in(&node)?.unix_seconds(),
        position::NUMBER,
        &git_fields(yard_log, &node),
    ))
}

/// The version of the state of the passport that `root` holds. A merge changes the passport and
/// records no Act, so the time of a root it left to be settled is a second after its latest Act:
/// past any key that a write minted within the second of that Act, as the close of a Yard Log did.
#[must_use]
pub fn of_root(root: &Root) -> Stated {
    let record = root_fields(root.key, &passport(root));
    let merged = u64::from(root.unsettled_since.is_some());
    Stated::new(latest(root).unix_seconds() + merged, root.revision, &record)
}

/// The latest time of an Act that `root` holds: each change lists its Act among `acts`, those of an
/// Assembly's records with the others, but for the opening.
fn latest(root: &Root) -> Time {
    let acts = root.acts.iter().map(|act| act.at);
    acts.fold(root.opened.at, Time::max)
}

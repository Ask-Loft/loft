//! What a write of Yard Log puts into the outbox in connected mode: an entry for each version of a
//! block it adds, for a new version of each activity file and totals file it saves, and for the
//! version of `git.yaml` it saves, and for the version of Yard Log's passport it changes, through
//! the outbox's own `put`, but for a version that no batch could carry; and the warning that names
//! each version left out. Once the entries of a write are in place, those of the versions of session
//! files that it replaced are removed. An entry holds a version's record, not the file's own text:
//! `yardlog` writes it without the names of accounts in home directories' paths.

use std::collections::BTreeSet;
use std::fmt;

use yardlog::YardLog;
use yardlog::codec::connected::batch::{
    Passport, SessionFileOf, fits_alone, git_record, record, root_record, session_record,
};
use yardlog::codec::connected::state::least_key_of_session;
use yardlog::record::keys::{VersionKey, YardLogKey};

use crate::YardStoreError;
use crate::outbox::{Outbox, Replacing};
use crate::session::SavedFile;

/// A version of `git.yaml` a write saved, to put into the outbox: its key and the file.
pub(crate) struct SavedPosition {
    pub(crate) key: VersionKey,
    pub(crate) bytes: Vec<u8>,
}

/// A version of Yard Log's passport a write changed, to put into the outbox: its key and the
/// passport.
pub(crate) struct SavedRoot {
    pub(crate) key: VersionKey,
    pub(crate) passport: Passport,
}

/// Why a version has no entry in the outbox.
pub(crate) enum LeftOut {
    /// Its file does not read.
    Unread,
    /// Its batch of one would be larger than a batch carries.
    TooLarge,
    /// The outbox could not be written.
    Unwritten(YardStoreError),
}

impl fmt::Display for LeftOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread => f.write_str("it does not read"),
            Self::TooLarge => f.write_str("larger than a batch carries"),
            Self::Unwritten(error) => error.fmt(f),
        }
    }
}

/// `record`, unless no batch could carry it.
pub(crate) fn carried(record: String) -> Result<String, LeftOut> {
    if fits_alone(&record) {
        Ok(record)
    } else {
        Err(LeftOut::TooLarge)
    }
}

/// Puts into `outbox` the entry of the version `key`, whose record is `record`, `None` where its
/// file does not read, unless no batch could carry it.
fn put(outbox: &Outbox, key: VersionKey, record: Option<String>) -> Result<(), LeftOut> {
    let record = carried(record.ok_or(LeftOut::Unread)?)?;
    outbox.put(key, &record).map_err(LeftOut::Unwritten)
}

/// Puts into `outbox` an entry for each version of `log` whose key `before` does not hold and
/// that no merge brought in, one for a new version of each activity file and totals file of
/// `sessions`, the session files the write saved, one for `position`, the version of `git.yaml`
/// it saved, and one for `root`, the version of Yard Log's passport it changed, where there is
/// one: how many it put, and a warning that names the outbox and each version left out of it,
/// where any was.
pub(crate) fn put_new(
    outbox: &Outbox,
    before: &BTreeSet<VersionKey>,
    log: &YardLog,
    sessions: &[SavedFile],
    position: Option<&SavedPosition>,
    root: Option<&SavedRoot>,
) -> (usize, Option<String>) {
    let mut count = 0;
    let mut left_out = Vec::new();
    let new = log
        .versions()
        .filter(|(_, _, version)| !before.contains(&version.key) && version.arrived.is_none());
    for (stage, block, version) in new {
        let record = record(log.root.key, stage, block, version);
        match put(outbox, version.key, Some(record)) {
            Ok(()) => count += 1,
            Err(why @ LeftOut::TooLarge) => left_out.push(format!("of {} ({why})", block.id)),
            Err(why) => left_out.push(format!("{} ({why})", version.key)),
        }
    }
    if let Some(position) = position {
        let record = git_record(log.root.key, position.key, &position.bytes);
        match put(outbox, position.key, record) {
            Ok(()) => count += 1,
            Err(why) => left_out.push(format!("{} of git.yaml ({why})", position.key)),
        }
    }
    if let Some(root) = root {
        let record = root_record(log.root.key, root.key, &root.passport);
        match put(outbox, root.key, Some(record)) {
            Ok(()) => count += 1,
            Err(why) => left_out.push(format!("{} of the passport ({why})", root.key)),
        }
    }
    // Last, since it removes the entries of the versions replaced.
    let (sessions_put, sessions_left_out) = put_sessions(outbox, log.root.key, sessions);
    left_out.extend(sessions_left_out);
    (count + sessions_put, warning(outbox, &left_out))
}

/// Puts an entry for a new version of each activity file and totals file of `files`, of the Yard
/// Log `yard_log`, and then removes the entries of the versions that those it put replace: how many
/// it put, and each file it left out, with why.
pub(crate) fn put_sessions(
    outbox: &Outbox,
    yard_log: YardLogKey,
    files: &[SavedFile],
) -> (usize, Vec<String>) {
    let mut count = 0;
    let mut left_out = Vec::new();
    let mut replacing = Vec::new();
    for file in files.iter().filter(|file| file.kind.is_sent()) {
        let (key, kind) = (VersionKey::mint(), file.kind.folder());
        let record = session_record(yard_log, &file.session, kind, key, &file.bytes);
        match put(outbox, key, record) {
            Ok(()) => {
                count += 1;
                replacing.extend(file.replaced.as_deref().map(|replaced| Replacing {
                    key,
                    of: SessionFileOf {
                        yard_log,
                        session: file.session.clone(),
                        kind: kind.to_owned(),
                    },
                    since: least_key_of_session(replaced),
                }));
            }
            Err(why) => left_out.push(format!("of {} ({why})", file.kind.name(&file.session))),
        }
    }
    outbox.give_way(&replacing);
    (count, left_out)
}

/// The warning that names `outbox` and each version `left_out` of it, where any was.
pub(crate) fn warning(outbox: &Outbox, left_out: &[String]) -> Option<String> {
    (!left_out.is_empty()).then(|| {
        format!(
            "the outbox {} could not take version {}; it is saved in Yard Log and will not be sent to Yard Server",
            outbox.dir().display(),
            left_out.join(", ")
        )
    })
}

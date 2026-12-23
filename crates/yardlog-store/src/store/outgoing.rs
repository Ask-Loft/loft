//! What a write of Yard Log puts into the outbox in connected mode: an entry for each version of a
//! block it adds, for a new version of each activity file and totals file it saves, and for the
//! version of `git.yaml` it saves, and for the version of Yard Log's passport it changes, through
//! the outbox's own `put`; and the warning that names each version the outbox could not take. An
//! entry holds a version's record, not the file's own text: `yardlog` writes it without the names
//! of accounts in home directories' paths.

use std::collections::BTreeSet;

use yardlog::YardLog;
use yardlog::codec::connected::batch::{
    Passport, fits_alone, git_record, record, root_record, session_record,
};
use yardlog::record::keys::{VersionKey, YardLogKey};

use crate::outbox::Outbox;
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
    let mut put = 0;
    let mut left_out = Vec::new();
    let new = log
        .versions()
        .filter(|(_, _, version)| !before.contains(&version.key) && version.arrived.is_none());
    for (stage, block, version) in new {
        let record = record(log.root.key, stage, block, version);
        match outbox.put(version.key, &record) {
            Ok(()) => put += 1,
            Err(error) => left_out.push(format!("{} ({error})", version.key)),
        }
    }
    let (sessions_put, sessions_left_out) = put_sessions(outbox, log.root.key, sessions);
    left_out.extend(sessions_left_out);
    if let Some(position) = position {
        match put_position(outbox, log.root.key, position) {
            Ok(()) => put += 1,
            Err(why) => left_out.push(format!("{} of git.yaml ({why})", position.key)),
        }
    }
    if let Some(root) = root {
        let record = root_record(log.root.key, root.key, &root.passport);
        match outbox.put(root.key, &record) {
            Ok(()) => put += 1,
            Err(error) => left_out.push(format!("{} of the passport ({error})", root.key)),
        }
    }
    (put + sessions_put, warning(outbox, &left_out))
}

/// Puts an entry for the version of `git.yaml` a write saved, of the Yard Log `yard_log`: why it
/// put none, where it did not.
fn put_position(
    outbox: &Outbox,
    yard_log: YardLogKey,
    position: &SavedPosition,
) -> Result<(), String> {
    let record = git_record(yard_log, position.key, &position.bytes)
        .ok_or_else(|| "it does not read".to_owned())?;
    outbox
        .put(position.key, &record)
        .map_err(|error| error.to_string())
}

/// Puts an entry for a new version of each activity file and totals file of `files`, of the Yard
/// Log `yard_log`, unless its batch of one would be larger than a batch carries: how many it put,
/// and each file it left out, with why.
pub(crate) fn put_sessions(
    outbox: &Outbox,
    yard_log: YardLogKey,
    files: &[SavedFile],
) -> (usize, Vec<String>) {
    let mut put = 0;
    let mut left_out = Vec::new();
    for file in files.iter().filter(|file| file.kind.is_sent()) {
        let (key, name) = (VersionKey::mint(), file.kind.name(&file.session));
        let kind = file.kind.folder();
        let Some(record) = session_record(yard_log, &file.session, kind, key, &file.bytes) else {
            left_out.push(format!("of {name} (it does not read)"));
            continue;
        };
        if !fits_alone(&record) {
            left_out.push(format!("of {name} (larger than a batch carries)"));
            continue;
        }
        match outbox.put(key, &record) {
            Ok(()) => put += 1,
            Err(error) => left_out.push(format!("of {name} ({error})")),
        }
    }
    (put, left_out)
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

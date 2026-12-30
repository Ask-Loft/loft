//! The versions a Yard Log holds, whenever and wherever they were written, as the records connected
//! mode sends: each version of a block or stage that an agent wrote under its own key, and the
//! state of each session's activity file and totals file, of `git.yaml` and of the passport, each
//! under the key that the state gives.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;

use loft_ports::io_error;
use yardlog::actor::identity::SessionKey;
use yardlog::codec::connected::batch::record;
use yardlog::codec::connected::state::{self, Stated};
use yardlog::codec::{FileError, ROOT, position};
use yardlog::record::keys::VersionKey;
use yardlog::{Format, YardLog, YardLogKey};

use super::outgoing::carried;
use super::{Held, YardStore};
use crate::YardStoreError;
use crate::outbox::{LeftOut, Source, Version};
use crate::session::SessionFile;

/// What a Yard Log holds to send.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    pub versions: Vec<Version>,
    /// The files that do not read and the versions that no batch carries.
    pub left_out: Vec<LeftOut>,
}

/// A branch's Yard Log as its history is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Past {
    /// The branch has no Yard Log.
    Absent,
    Held(History),
    /// Yard Log is written in a format newer than this `loft` reads.
    Newer(Format),
    /// Yard Log's folder holds a symbolic link, which this names by its path from there: nothing of
    /// it is read, since the link may lead to a file of another repository.
    Linked(String),
}

impl YardStore {
    /// Every version Yard Log's folder holds, unsettled where a merge left it so, read under Yard
    /// Log's lock, which is gone once it is given. A session's live copy does not count. It asks
    /// for no outbox and settles nothing. A version that an Act of the person wrote is none to
    /// send, so it is not among those left out either.
    ///
    /// # Errors
    ///
    /// As [`YardStore::read`].
    pub fn history(&self) -> Result<Past, YardStoreError> {
        // Before the lock too: taking it finishes a write cut short, which writes into the folder.
        if let Some(link) = self.folder.link() {
            return Ok(Past::Linked(link));
        }
        let _locked = self.locked()?;
        // And under it, since one may have been put there while the lock was waited for.
        if let Some(link) = self.folder.link() {
            return Ok(Past::Linked(link));
        }
        Ok(match self.load()?.0 {
            Held::Absent => Past::Absent,
            Held::Newer(format) => Past::Newer(format),
            Held::Log(log) => Past::Held(self.history_of(&log)),
        })
    }

    /// The history of `log`, as the folder holds it.
    fn history_of(&self, log: &YardLog) -> History {
        let yard_log = log.root.key;
        let mut history = History::default();
        history.add_state(ROOT, Ok(state::of_root(&log.root)));
        match self.folder.read(position::FILE) {
            Ok(None) => {}
            Ok(Some(bytes)) => {
                history.add_state(position::FILE, state::of_git(yard_log, &bytes));
            }
            Err(error) => history.leave_out(position::FILE, &error),
        }
        for kind in SessionFile::ALL.into_iter().filter(|kind| kind.is_sent()) {
            self.add_sessions(kind, yard_log, &mut history);
        }
        let sent = log
            .versions()
            .filter(|(_, _, version)| !version.is_the_person_s());
        for (stage, block, version) in sent {
            let record = record(yard_log, stage, block, version);
            history.add(Source::Block(block.id.to_string()), version.key, record);
        }
        history
    }

    /// Adds to `history` the state of each session's file of `kind` in Yard Log's folder, in the
    /// order of the files' names. A folder or a file that cannot be read is left out by its name,
    /// as is a file whose name is no session's id: a write makes none, but what syncs the folder
    /// may.
    fn add_sessions(&self, kind: SessionFile, yard_log: YardLogKey, history: &mut History) {
        let dir = self.folder().join(kind.folder());
        let listed = fs::read_dir(&dir).and_then(Iterator::collect::<Result<Vec<_>, _>>);
        let entries = match listed {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => return history.leave_out(kind.folder(), &io_error(&dir)(error)),
        };
        let mut paths: Vec<_> = entries.iter().map(fs::DirEntry::path).collect();
        paths.retain(|path| path.extension() == Some(OsStr::new("yaml")));
        paths.sort();
        for path in paths {
            let stem = path.file_stem().unwrap_or_default();
            let of = kind.name(&stem.to_string_lossy());
            let named = stem
                .to_str()
                .filter(|stem| SessionKey::parse(stem).is_valid());
            let Some(session) = named else {
                history.left_out.push(LeftOut {
                    of: Source::File(of),
                    reason: "its name is no session's id".to_owned(),
                });
                continue;
            };
            match fs::read(&path) {
                Ok(bytes) => {
                    let stated = state::of_session(yard_log, session, kind.folder(), &bytes);
                    history.add_state(&of, stated);
                }
                Err(error) => history.leave_out(&of, &io_error(&path)(error)),
            }
        }
    }
}

impl History {
    /// Adds the version of the state of the file `of`, where it reads.
    fn add_state(&mut self, of: &str, stated: Result<Stated, FileError>) {
        match stated {
            Ok(stated) => self.add(Source::File(of.to_owned()), stated.key, stated.record),
            Err(FileError { error, .. }) => self.leave_out(of, &error),
        }
    }

    /// Adds the version `key` of `of`, unless no batch could carry its record.
    fn add(&mut self, of: Source, key: VersionKey, record: String) {
        match carried(record) {
            Ok(record) => self.versions.push(Version { key, of, record }),
            Err(why) => self.left_out.push(LeftOut {
                of,
                reason: why.to_string(),
            }),
        }
    }

    /// Leaves out the file `of`, which `error` kept from being read.
    fn leave_out(&mut self, of: &str, error: &dyn std::fmt::Display) {
        self.left_out.push(LeftOut {
            of: Source::File(of.to_owned()),
            reason: format!("it does not read: {error}"),
        });
    }
}

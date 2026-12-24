//! The session files of a store's Yard Log: where each lies in Yard Log's folder, and the live
//! copies under the worktree's own git directory that a write brings into the folder.

use std::fs;
use std::path::PathBuf;

use loft_ports::io_error;
use loft_ports::journal::Changes;
use loft_ports::path::RelPath;
use loft_ports::sync::{read_if_present, replace_synced};

use super::YardStore;
use super::outgoing::{self, SavedPosition, SavedRoot};
use crate::YardStoreError;
use crate::session::{SavedFile, SessionFile, checked, listed, live_dir, saves_over};

/// The session files a write saves into Yard Log's folder, and whether it saved every live copy
/// that differs.
pub(crate) struct Saved {
    pub(crate) files: Vec<SavedFile>,
    pub(crate) all: bool,
    /// The version of `git.yaml` the write saved, in connected mode, where it saved one.
    pub(crate) position: Option<SavedPosition>,
    /// The version of Yard Log's passport the write changed, in connected mode, where it changed it.
    pub(crate) root: Option<SavedRoot>,
}

impl YardStore {
    /// The path of a session's file in Yard Log's folder.
    #[must_use]
    pub fn session_path(&self, file: SessionFile, session: &str) -> PathBuf {
        self.folder().join(file.name(session))
    }

    /// The directory of the live copies of this Yard Log's session files.
    #[must_use]
    pub fn live_dir(&self) -> PathBuf {
        live_dir(&self.place.git_yard, self.branch())
    }

    /// The path of the live copy of a session's file.
    #[must_use]
    pub fn live_session_path(&self, file: SessionFile, session: &str) -> PathBuf {
        self.live_dir().join(file.name(session))
    }

    /// Replaces the live copy of a session's file with `bytes`, through a temporary file beside
    /// it renamed into place.
    ///
    /// # Errors
    ///
    /// `session` cannot name a file, or the file cannot be written.
    pub fn write_session(
        &self,
        file: SessionFile,
        session: &str,
        bytes: &[u8],
    ) -> Result<(), YardStoreError> {
        checked(session)?;
        let path = self.live_session_path(file, session);
        let dir = path.parent().expect("a session's file lies in a folder");
        fs::create_dir_all(dir).map_err(io_error(dir))?;
        Ok(replace_synced(&path, bytes, false)?)
    }

    /// Rewrites a session's file, as a command that upgrades the files does outside the session's
    /// events: its live copy where there is one, as [`Self::write_session`] does, and its copy in
    /// Yard Log's folder, saved through the journal under Yard Log's lock, so that the next
    /// commit carries the rewrite. In connected mode it puts a new version of an activity file or
    /// totals file into the outbox, in place of the version it replaces where that one still
    /// waits: the warning that names it, where the outbox could not take it.
    ///
    /// # Errors
    ///
    /// `session` cannot name a file, the lock cannot be taken, Yard Log cannot be read, or the file
    /// cannot be written.
    pub fn rewrite_session(
        &self,
        file: SessionFile,
        session: &str,
        bytes: &[u8],
    ) -> Result<Option<String>, YardStoreError> {
        checked(session)?;
        let outbox = self.outbox();
        if self.live_session_path(file, session).is_file() {
            self.write_session(file, session, bytes)?;
        }
        let _locked = self.locked()?;
        // Changed by no write of Yard Log, the file is sent from here, as a write sends its own,
        // to the Yard Log whose root is read before the rewrite is saved. A root that does not
        // read leaves the rewrite as it is without connected mode, and the file unsent.
        let sending = outbox.as_ref().map(|outbox| {
            let root = self.root_unlocked().ok().flatten().and_then(Result::ok);
            // A copy that cannot be read is replaced all the same, as one that says nothing.
            let replaced = read_if_present(&self.session_path(file, session));
            let replaced = replaced.unwrap_or_else(|_| Some(Vec::new()));
            (outbox, root.map(|root| root.key), replaced)
        });
        let mut changes = Changes::default();
        changes
            .write
            .insert(self.folder_file(file, session), bytes.to_vec());
        self.journal().save(&changes)?;
        let Some((outbox, yard_log, replaced)) = sending else {
            return Ok(None);
        };
        let Some(yard_log) = yard_log else {
            let unread = format!("of {} (Yard Log's root does not read)", file.name(session));
            return Ok(outgoing::warning(outbox, &[unread]));
        };
        let saved = SavedFile {
            kind: file,
            session: session.to_owned(),
            bytes: bytes.to_vec(),
            replaced,
        };
        let (_, left_out) = outgoing::put_sessions(outbox, yard_log, &[saved]);
        Ok(outgoing::warning(outbox, &left_out))
    }

    /// Session `session`'s file of `kind`: its live copy where there is one, else the copy in
    /// Yard Log's folder; none where neither can be read.
    #[must_use]
    pub fn session_file(&self, kind: SessionFile, session: &str) -> Option<Vec<u8>> {
        fs::read(self.live_session_path(kind, session))
            .or_else(|_| fs::read(self.session_path(kind, session)))
            .ok()
    }

    /// Every session's file of `kind`, by the session key that names it, in the order of their
    /// keys: each one's live copy where there is one, else its copy in Yard Log's folder. A file
    /// that cannot be read is left out, since only its own session's events change it and the
    /// next event writes it whole again.
    #[must_use]
    pub fn session_files(&self, kind: SessionFile) -> Vec<(String, Vec<u8>)> {
        let mut files = listed(&self.folder().join(kind.folder()));
        files.extend(listed(&self.live_dir().join(kind.folder())));
        files.into_iter().collect()
    }

    /// Adds to `changes` each live copy whose bytes differ from its copy in Yard Log's folder,
    /// leaving a copy of a format this `loft` does not write as it is: each file it adds, and
    /// whether no live copy was left unsaved because its folder copy could not be read.
    pub(crate) fn save_live(&self, changes: &mut Changes) -> Saved {
        let mut saved = Saved {
            files: Vec::new(),
            all: true,
            position: None,
            root: None,
        };
        let live = SessionFile::ALL.into_iter().flat_map(|kind| {
            let files = listed(&self.live_dir().join(kind.folder()));
            files
                .into_iter()
                .map(move |(session, bytes)| (kind, session, bytes))
        });
        for (kind, session, bytes) in live {
            // A folder copy that cannot be read is left, as every reader leaves it, rather than
            // refuse the write it does not belong to.
            let Ok(folder) = read_if_present(&self.session_path(kind, &session)) else {
                saved.all = false;
                continue;
            };
            if saves_over(kind, folder.as_deref(), &bytes) {
                changes
                    .write
                    .insert(self.folder_file(kind, &session), bytes.clone());
                saved.files.push(SavedFile {
                    kind,
                    session,
                    bytes,
                    replaced: folder,
                });
            }
        }
        saved
    }

    /// Removes the live copies kept under this branch's name, where they can be removed.
    pub(crate) fn remove_live(&self) {
        let _ = fs::remove_dir_all(self.live_dir());
    }

    /// Moves to this branch's name the live copies kept under `was`, the name Yard Log had at its
    /// last write, where the branch was renamed since: each one this branch's name keeps no copy
    /// of yet. A copy that is not moved stays where it is, and the write goes on without it; only
    /// the directories the moves emptied are removed.
    pub(crate) fn adopt_live(&self, was: &str) {
        let from = live_dir(&self.place.git_yard, was);
        if was == self.branch() || !from.is_dir() {
            return;
        }
        let kept = SessionFile::ALL.into_iter().flat_map(|kind| {
            let sessions = listed(&from.join(kind.folder())).into_keys();
            sessions.map(move |session| (kind, session))
        });
        for (kind, session) in kept {
            let to = self.live_session_path(kind, &session);
            if !to.exists() {
                let _ = fs::create_dir_all(self.live_dir().join(kind.folder()));
                let _ = fs::rename(from.join(kind.name(&session)), to);
            }
        }
        for kind in SessionFile::ALL {
            let _ = fs::remove_dir(from.join(kind.folder()));
        }
        let _ = fs::remove_dir(&from);
    }

    /// A session's file in Yard Log's folder, by its path from the top of the worktree.
    fn folder_file(&self, kind: SessionFile, session: &str) -> RelPath {
        self.folder.rel_path(&kind.name(session))
    }
}

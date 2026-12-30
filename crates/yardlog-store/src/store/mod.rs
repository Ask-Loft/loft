//! One branch's Yard Log, read and written whole. A write takes the branch's lock for as long as
//! it lasts and no longer, first finishes or undoes a write that was interrupted, reads Yard Log
//! as it now is, and saves only the files whose bytes change, through the journal. A read takes
//! the same lock for as long as it reads, so it never sees a write half done.

mod history;
mod labels;
mod outgoing;
mod parent;
mod position;
mod sessions;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use loft_ports::journal::Journal;
use yardlog::codec::connected::batch;
use yardlog::codec::{FileError, Partial, ROOT, read_partial};
use yardlog::log::Root;
use yardlog::record::keys::{VersionKey, YardLogKey};
use yardlog::{Format, Lineage, SubmissionKey, YardLog};

use crate::files::{Folder, Read, YARD, file_name};
use crate::git::{RootFile, YardGit};
use crate::home::{Home, HomeFile};
use crate::outbox::Outbox;
use crate::{Place, YardStoreError};
use loft_ports::lock::{self, Locked};

pub use history::{History, Past};

/// Yard Log as a read finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// The branch has no Yard Log yet.
    Absent,
    Log(Box<YardLog>),
    /// Yard Log is written in a format newer than this `loft` reads.
    Newer(Format),
}

/// What a write returned, the files it wrote, by their paths from the top of the worktree, how
/// many entries it put into the outbox, and a warning that names each version the outbox could
/// not take, where any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updated<T> {
    pub value: T,
    pub written: Vec<String>,
    pub outboxed: usize,
    pub unsent: Option<String>,
}

/// The store of one branch's Yard Log in one worktree.
#[derive(Debug, Clone)]
pub struct YardStore {
    place: Place,
    branch: String,
    folder: Folder,
    /// The machine's `~/.yard/`, whose chains of continuations each log read carries; with
    /// none, a log compares sessions as they are.
    home: Option<Home>,
    copies: Copies,
}

/// How a write learns of the outbox it copies each new version into in connected mode.
#[derive(Debug, Clone)]
enum Copies {
    /// It is known: none where connected mode is off.
    Into(Option<Outbox>),
    /// Each write asks for the outbox of the worktree whose Yard Log it writes.
    Found(fn(&Path) -> Option<Outbox>),
}

impl YardStore {
    /// The store of the Yard Log of the branch the worktree is on.
    ///
    /// # Errors
    ///
    /// The worktree is on a detached HEAD, or its branch cannot name a folder.
    pub fn new(place: Place) -> Result<Self, YardStoreError> {
        let branch = place.branch()?.to_owned();
        let folder = Folder::of(&place.tree, &branch)?;
        Ok(Self {
            place,
            branch,
            folder,
            home: Home::from_env(),
            copies: Copies::Into(None),
        })
    }

    /// The store, reading the chains of continuations from `home` in place of `~/.yard/`.
    #[must_use]
    pub fn with_home(self, home: Option<Home>) -> Self {
        Self { home, ..self }
    }

    /// The store, copying each version a write adds into `outbox`, in connected mode.
    #[must_use]
    pub fn with_outbox(self, outbox: Option<Outbox>) -> Self {
        Self {
            copies: Copies::Into(outbox),
            ..self
        }
    }

    /// The store, copying each version a write adds into the outbox that `found` gives for the
    /// worktree, if it gives one. Each write asks once, before it takes Yard Log's lock, and a
    /// read never does.
    #[must_use]
    pub fn finding_outbox(self, found: fn(&Path) -> Option<Outbox>) -> Self {
        Self {
            copies: Copies::Found(found),
            ..self
        }
    }

    /// The outbox a write of this Yard Log copies into, where connected mode is on.
    fn outbox(&self) -> Option<Outbox> {
        match &self.copies {
            Copies::Into(outbox) => outbox.clone(),
            Copies::Found(found) => found(self.tree()),
        }
    }

    /// The top of the worktree whose branch's Yard Log the store holds.
    #[must_use]
    pub fn tree(&self) -> &Path {
        &self.place.tree
    }

    /// The repository's common directory, which every worktree of the repository shares.
    #[must_use]
    pub fn common_dir(&self) -> &Path {
        &self.place.common_dir
    }

    /// Takes the lease on `submission` for the wait `holder` names, as [`Place::lease_as`]
    /// does: none where another wait holds it.
    ///
    /// # Errors
    ///
    /// The lease's file cannot be locked, or its holder's file cannot be written.
    pub fn lease_as(
        &self,
        submission: SubmissionKey,
        holder: &[u8],
    ) -> Result<Option<Locked>, YardStoreError> {
        self.place.lease_as(submission, holder)
    }

    /// Who holds the lease on `submission`, as its holder recorded it, as
    /// [`Place::lease_holder`] reads it.
    ///
    /// # Errors
    ///
    /// The holder's file cannot be read.
    pub fn lease_holder(
        &self,
        submission: SubmissionKey,
    ) -> Result<Option<Vec<u8>>, YardStoreError> {
        self.place.lease_holder(submission)
    }

    #[must_use]
    pub fn branch(&self) -> &str {
        &self.branch
    }

    /// Yard Log's folder.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        self.folder.path()
    }

    /// Yard Log's folder from the top of the worktree, `.yard/<branch>`.
    #[must_use]
    pub fn folder_rel(&self) -> &str {
        self.folder.rel()
    }

    /// The root of the Yard Log with `key` in this folder, as git is asked for it in a revision.
    #[must_use]
    pub fn root_file(&self, key: YardLogKey) -> RootFile {
        RootFile::of(&self.branch, key)
    }

    /// The lock under which one write at a time is applied to this Yard Log.
    #[must_use]
    pub fn lock_path(&self) -> PathBuf {
        self.place
            .git_yard
            .join(format!("{}.lock", file_name(&self.branch)))
    }

    /// The journal through which this Yard Log's files are saved.
    #[must_use]
    pub fn journal(&self) -> Journal {
        let dir = self
            .place
            .git_yard
            .join(format!("{}.save", file_name(&self.branch)));
        Journal::new(&self.place.tree, dir).keeping(YARD)
    }

    /// Yard Log as it is.
    ///
    /// # Errors
    ///
    /// A file of Yard Log does not read, an interrupted write cannot be finished, or the lock
    /// cannot be taken.
    pub fn read(&self) -> Result<Held, YardStoreError> {
        let _locked = self.locked()?;
        Ok(self.load()?.0)
    }

    /// Yard Log for what this `loft` can read of it, as Yard Log of a newer format is shown:
    /// none where the branch has no Yard Log. It is never written.
    ///
    /// # Errors
    ///
    /// The root does not read even so, a file cannot be read, an interrupted write cannot be
    /// finished, or the lock cannot be taken.
    pub fn read_partial(&self) -> Result<Option<Partial>, YardStoreError> {
        let _locked = self.locked()?;
        let Some(root) = self.folder.root()? else {
            return Ok(None);
        };
        let (partial, _) = self.with_files(|stage| read_partial(&root, stage))?;
        Ok(Some(partial))
    }

    /// Applies one write: `change` is given Yard Log as it is, none where the branch has none,
    /// and returns Yard Log as it is to be written, or refuses and changes nothing.
    ///
    /// # Errors
    ///
    /// `change` refuses; a file of Yard Log does not read; Yard Log is of a newer format; an
    /// interrupted write cannot be finished; or a file cannot be written. A write that fails
    /// before its journal commits leaves every file as it was, and one that fails after is
    /// finished by the next.
    pub fn update<T, E>(
        &self,
        change: impl FnOnce(Option<YardLog>) -> Result<(YardLog, T), E>,
    ) -> Result<Updated<T>, E>
    where
        E: From<YardStoreError>,
    {
        self.update_with_git(None, change)
    }

    /// [`Self::update`], saving where the branch stands in git, as `git` answers, in `git.yaml`
    /// where the write records an Act (the Feature "Keep the branch's position in git"); with no
    /// git, it saves no position.
    ///
    /// # Errors
    ///
    /// As [`Self::update`]; git's own failures leave `git.yaml` as it is and fail nothing.
    pub fn update_with_git<T, E>(
        &self,
        git: Option<&YardGit>,
        change: impl FnOnce(Option<YardLog>) -> Result<(YardLog, T), E>,
    ) -> Result<Updated<T>, E>
    where
        E: From<YardStoreError>,
    {
        let outbox = self.outbox();
        let _locked = self.locked()?;
        let (held, read) = self.load()?;
        // Yard Log's passport as the write read it from the folder, before a rename or a settling;
        // only where a version of it can reach the outbox.
        let passport_before = match &held {
            Held::Log(log) if outbox.is_some() => Some(batch::passport(&log.root)),
            _ => None,
        };
        let current = match held {
            Held::Absent => {
                // The page server keeps live copies only while Yard Log is open, so any found as
                // it opens were left by an earlier Yard Log under the branch's name.
                self.remove_live();
                None
            }
            Held::Log(log) => {
                self.adopt_live(&log.root.branch);
                Some(self.renamed(*log))
            }
            Held::Newer(found) => {
                return Err(YardStoreError::Newer {
                    found,
                    writes: Format::CURRENT,
                }
                .into());
            }
        };
        // Only the outbox needs the versions held before the change.
        let before = match (&outbox, &current) {
            (Some(_), Some(log)) => version_keys(log),
            _ => BTreeSet::new(),
        };
        let revision = current.as_ref().map_or(0, |log| log.root.revision);
        // Minted before the change, so that it is smaller than the key of each version it adds;
        // only where a version of `git.yaml` can reach the outbox.
        let position_key = (git.is_some() && outbox.is_some()).then(VersionKey::mint);
        // Minted before the change as the position's key is, for a new version of the passport.
        let root_key = outbox.is_some().then(VersionKey::mint);
        let (next, value) = change(current)?;
        let mut changes = self.folder.changes(&read, &next);
        let mut saved = self.save_live(&mut changes);
        let position = git.and_then(|git| self.save_position(git, &mut changes, revision, &next));
        saved.position = position_key
            .zip(position)
            .map(|(key, bytes)| outgoing::SavedPosition { key, bytes });
        saved.root = root_key.and_then(|key| {
            let after = batch::passport(&next.root);
            (passport_before.as_ref() != Some(&after)).then_some(outgoing::SavedRoot {
                key,
                passport: after,
            })
        });
        self.journal()
            .save(&changes)
            .map_err(YardStoreError::from)?;
        // Copied once the write is saved and before the lock is released: the outbox never holds
        // a version Yard Log does not.
        let (outboxed, unsent) = outbox.as_ref().map_or((0, None), |outbox| {
            let (position, root) = (saved.position.as_ref(), saved.root.as_ref());
            outgoing::put_new(outbox, &before, &next, &saved.files, position, root)
        });
        if next.is_closed() && saved.all {
            // Saved above, the live copies take no more events once Yard Log is closed; one left
            // behind holds what the folder holds, so a failure to remove it loses nothing. A copy
            // that could not be saved is kept, with the rest.
            self.remove_live();
        }
        Ok(Updated {
            value,
            written: changes
                .write
                .keys()
                .map(|path| path.as_str().to_owned())
                .collect(),
            outboxed,
            unsent,
        })
    }

    /// Yard Log whose folder was moved to the branch's new name, recording the new name and
    /// keeping the name it was opened with.
    fn renamed(&self, mut log: YardLog) -> YardLog {
        let root = &mut log.root;
        if root.branch != self.branch {
            let was = std::mem::replace(&mut root.branch, self.branch.clone());
            let opened = root.opened_as.take().unwrap_or(was);
            root.opened_as = (opened != self.branch).then_some(opened);
        }
        log
    }

    /// Yard Log's root alone, as a listing shows it, with no stage read: none where the branch
    /// has none, and the format of a root newer than this `loft` reads.
    ///
    /// # Errors
    ///
    /// The root does not read, an interrupted write cannot be finished, or the lock cannot be
    /// taken.
    pub fn read_root(&self) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        let _locked = self.locked()?;
        self.root_unlocked()
    }

    /// [`Self::read_root`], for a caller that holds the lock.
    fn root_unlocked(&self) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        let Some(bytes) = self.folder.root()? else {
            return Ok(None);
        };
        let unreadable = |error| YardStoreError::Unreadable {
            folder: self.folder.rel().to_owned(),
            error,
        };
        let format = yardlog::codec::read_format(&bytes).map_err(unreadable)?;
        if !format.is_known() {
            return Ok(Some(Err(format)));
        }
        let root = yardlog::codec::read_root(&bytes).map_err(unreadable)?;
        Ok(Some(Ok(root)))
    }

    /// Takes the branch's lock and finishes or undoes an interrupted write.
    pub(crate) fn locked(&self) -> Result<lock::Locked, YardStoreError> {
        let locked = lock::lock(&self.lock_path())?;
        self.journal().recover()?;
        Ok(locked)
    }

    /// Yard Log as it is, with the bytes of each file read for it, by name.
    fn load(&self) -> Result<(Held, Read), YardStoreError> {
        let Some(root) = self.folder.root()? else {
            return Ok((Held::Absent, Read::new()));
        };
        let (held, mut read) = self.with_files(|stage| YardLog::read_or_newer(&root, stage))?;
        read.insert(ROOT.to_owned(), root);
        let held = match held {
            Ok(mut log) => {
                log.lineage = self.lineage()?;
                Held::Log(Box::new(log))
            }
            Err(found) => Held::Newer(found),
        };
        Ok((held, read))
    }

    /// The chains of continuations and the T3 delegates the machine records.
    fn lineage(&self) -> Result<Lineage, YardStoreError> {
        let Some(home) = &self.home else {
            return Ok(Lineage::default());
        };
        let continuations = home.read(HomeFile::Continuations)?;
        let delegates = home.read(HomeFile::Delegates)?;
        Ok(Lineage::read(
            continuations.as_deref(),
            delegates.as_deref(),
        ))
    }

    /// Runs `reading` over the folder's files, keeping the bytes of each it reads; a file that
    /// cannot be read fails the whole read, and one that does not read names the folder.
    fn with_files<T>(
        &self,
        reading: impl FnOnce(&mut dyn FnMut(&str) -> Option<Vec<u8>>) -> Result<T, FileError>,
    ) -> Result<(T, Read), YardStoreError> {
        let mut failed = None;
        let mut read = Read::new();
        let value = reading(&mut |name| match self.folder.read(name) {
            Ok(bytes) => {
                if let Some(bytes) = &bytes {
                    read.insert(name.to_owned(), bytes.clone());
                }
                bytes
            }
            Err(error) => {
                failed.get_or_insert(error);
                None
            }
        });
        if let Some(error) = failed {
            return Err(error);
        }
        let value = value.map_err(|error| YardStoreError::Unreadable {
            folder: self.folder.rel().to_owned(),
            error,
        })?;
        Ok((value, read))
    }
}

/// The key of every version `log` holds.
fn version_keys(log: &YardLog) -> BTreeSet<yardlog::record::keys::VersionKey> {
    log.versions().map(|(_, _, version)| version.key).collect()
}

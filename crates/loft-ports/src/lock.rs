//! Locks on files, such as the lock under which one write at a time is applied to a branch's Yard
//! Log, the lease a running wait holds on its submission, and the turn of the quality gate's test
//! step. Each is the operating system's lock on an open file, so it is free the moment the process
//! that holds it ends, however it ends, and a lock left by a process that ended needs no
//! clearing. The files stay where they are, empty; removing one could part two processes that
//! each think they hold it. The file beside a lease that names its holder is removed when the
//! holder lets go; only a holder that was killed leaves its name, for the next to replace.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::clock::Clock;
use crate::shared::tell_of_lock;
use crate::sync::{read_if_present, replace_synced};
use crate::{PortError, io_error};

/// A lock this process holds, until it is dropped.
#[derive(Debug)]
pub struct Locked {
    file: File,
    path: PathBuf,
    /// The file that names the holder, where [`try_lock_as`] wrote one: removed before the lock
    /// is let go, so that a later holder's name is never read as this one's.
    named: Option<PathBuf>,
}

impl Locked {
    /// The locked file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        if let Some(named) = &self.named {
            let _ = fs::remove_file(named);
        }
        let _ = self.file.unlock();
    }
}

fn open(path: &Path) -> Result<File, PortError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(io_error(path))
}

/// Takes the lock on `path`, waiting while another process or another handle holds it. Where a
/// test shares its time with this run, it is told of the wait.
///
/// # Errors
///
/// The file cannot be created, opened or locked.
pub fn lock(path: &Path) -> Result<Locked, PortError> {
    let file = open(path)?;
    if !taken(file.try_lock(), path)? {
        let _told = tell_of_lock(path);
        file.lock().map_err(io_error(path))?;
    }
    Ok(Locked {
        file,
        path: path.to_owned(),
        named: None,
    })
}

/// Takes the lock on `path` where it is free, and none where another holds it.
///
/// # Errors
///
/// The file cannot be created, opened or locked.
pub fn try_lock(path: &Path) -> Result<Option<Locked>, PortError> {
    let file = open(path)?;
    Ok(taken(file.try_lock(), path)?.then(|| Locked {
        file,
        path: path.to_owned(),
        named: None,
    }))
}

/// Takes the lock on `path`, tried once and then again `every` so often until `clock` has run to
/// `until`: none where another holds it all that while. The clock is told of each wait.
///
/// # Errors
///
/// The file cannot be created, opened or locked.
pub fn lock_until(
    path: &Path,
    clock: &impl Clock,
    until: Duration,
    every: Duration,
) -> Result<Option<Locked>, PortError> {
    loop {
        if let Some(locked) = try_lock(path)? {
            return Ok(Some(locked));
        }
        let left = until.saturating_sub(clock.elapsed());
        if left.is_zero() {
            return Ok(None);
        }
        clock.wait_for_lock(path, every.min(left));
    }
}

/// Whether an `attempt` on the lock at `path` found it free and took it.
fn taken(attempt: Result<(), TryLockError>, path: &Path) -> Result<bool, PortError> {
    match attempt {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(io_error(path)(error)),
    }
}

/// Whether another holds the lock on `path` now. The probe only reads: it opens the file for
/// reading, tries a shared lock and lets it go at once, so a prober that may not write there, as
/// in a sandbox, still learns it, and a file that is missing is held by no one and is not
/// created. Every holder holds the lock exclusively, so a shared lock is refused while one does;
/// a shared lock, unlike an exclusive one, needs no write access where `flock` is emulated with
/// byte-range locks, as on NFS.
///
/// # Errors
///
/// The file cannot be opened or locked.
pub fn is_held(path: &Path) -> Result<bool, PortError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(io_error(path)(error)),
    };
    Ok(!taken(file.try_lock_shared(), path)?)
}

/// The file beside a lock that names its holder. It is a file of its own, not the lock's, since
/// on some systems a locked file cannot be read by another process.
fn holder_path(path: &Path) -> PathBuf {
    path.with_extension("holder")
}

/// Takes the lock on `path` where it is free, as [`try_lock`] does, and records `holder`, who
/// holds it, beside it.
///
/// # Errors
///
/// The file cannot be locked, or its holder's file cannot be written.
pub fn try_lock_as(path: &Path, holder: &[u8]) -> Result<Option<Locked>, PortError> {
    let Some(mut locked) = try_lock(path)? else {
        return Ok(None);
    };
    // Replaced whole, so that a reader sees one holder's name or the one before, never half of
    // either.
    let named = holder_path(path);
    replace_synced(&named, holder, false)?;
    locked.named = Some(named);
    Ok(Some(locked))
}

/// Who holds the lock on `path`, as [`try_lock_as`] recorded it, read without taking the lock,
/// so that looking never holds it from one that would take it: none where no holder has named
/// itself, as where the lock is free or its holder has not yet written its name. A holder takes
/// its name away before it lets go; only one that was killed leaves it.
///
/// # Errors
///
/// The holder's file cannot be read.
pub fn holder(path: &Path) -> Result<Option<Vec<u8>>, PortError> {
    read_if_present(&holder_path(path))
}

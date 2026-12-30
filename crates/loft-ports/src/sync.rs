//! Writing to disk so that a write survives a crash or a power loss: a file synced before it is
//! renamed into place, and a directory synced after a rename into it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{PortError, io_error};

/// A file's bytes, or none where it is not there.
///
/// # Errors
///
/// The file is there and cannot be read.
pub fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>, PortError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(path)(error)),
    }
}

/// Removes a file, where it is there.
///
/// # Errors
///
/// The file is there and cannot be removed.
pub fn remove_if_present(path: &Path) -> Result<(), PortError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(io_error(path)(error)),
    }
}

/// Replaces the file at `path` with `bytes`: written whole and synced to a temporary file beside
/// it, readable only by its owner where `private`, then moved into place, and the folder synced,
/// so a reader sees the old bytes or the new, never part of either. The folder must be there.
///
/// # Errors
///
/// The temporary file cannot be written, or cannot be moved into place.
pub fn replace_synced(path: &Path, bytes: &[u8], private: bool) -> Result<(), PortError> {
    replace(path, bytes, private, File::sync_all)?;
    sync_folder_of(path)
}

/// Replaces each of `files`, a name in the folder `dir` with its bytes, as [`replace_synced`] does
/// one, but syncs once for them all: each file's bytes are handed to the disk before it gets its
/// name, and `dir` is synced after the last, also where `files` gives none. On Apple's systems a
/// full sync makes the disk write down all it holds, at some milliseconds each, and the folder's
/// covers every file handed over before it.
///
/// # Errors
///
/// `files` gives an error, a file cannot be written or moved into place, or `dir` cannot be synced:
/// those before it are replaced, and synced where `dir` can be.
pub fn replace_all_synced<E: From<PortError>>(
    dir: &Path,
    files: impl IntoIterator<Item = Result<(String, Vec<u8>), E>>,
) -> Result<(), E> {
    let written: Result<(), E> = files.into_iter().try_for_each(|file| {
        let (name, bytes) = file?;
        Ok(replace(&dir.join(name), &bytes, false, hand_over)?)
    });
    let synced = sync_dir(dir);
    written?;
    Ok(synced?)
}

/// Hands a file's bytes to the disk.
#[cfg(target_vendor = "apple")]
fn hand_over(file: &File) -> io::Result<()> {
    Ok(rustix::fs::fsync(file)?)
}

/// Hands a file's bytes to the disk.
#[cfg(not(target_vendor = "apple"))]
fn hand_over(file: &File) -> io::Result<()> {
    file.sync_all()
}

/// Replaces the file at `path` with `bytes` through a temporary file beside it, which `sync` syncs
/// before it is moved into place.
fn replace(path: &Path, bytes: &[u8], private: bool, sync: SyncFile) -> Result<(), PortError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = path.with_file_name(format!(
        ".{name}.{}.{}.tmp",
        process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let written = write_new(&temporary, bytes, private, sync)
        .and_then(|()| move_into_place(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// How a file's bytes reach the disk before the file is given its name.
type SyncFile = fn(&File) -> io::Result<()>;

/// Syncs the folder `path` names, where it names one.
fn sync_folder_of(path: &Path) -> Result<(), PortError> {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => sync_dir(dir),
        _ => Ok(()),
    }
}

/// Creates the empty file `path`, readable only by its owner, and syncs its folder, which must be
/// there. What is there already stays as it is, however late it came.
///
/// # Errors
///
/// Nothing is there, and the file cannot be created.
pub fn create_if_absent(path: &Path) -> Result<(), PortError> {
    match write_new(path, b"", true, File::sync_all) {
        Err(error) if !path.exists() => Err(error),
        Err(_) => Ok(()),
        Ok(()) => sync_folder_of(path),
    }
}

/// Writes a new file, synced by `sync`, readable only by its owner where `private`.
fn write_new(path: &Path, bytes: &[u8], private: bool, sync: SyncFile) -> Result<(), PortError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut handle = options.open(path).map_err(io_error(path))?;
    handle.write_all(bytes).map_err(io_error(path))?;
    sync(&handle).map_err(io_error(path))
}

/// Writes `bytes` to a new file at `path`, synced to disk.
///
/// # Errors
///
/// The file cannot be created, written or synced.
pub fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), PortError> {
    let mut file = fs::File::create(path).map_err(io_error(path))?;
    file.write_all(bytes).map_err(io_error(path))?;
    file.sync_all().map_err(io_error(path))
}

/// Syncs a directory, so the renames into it survive a power loss. Only Unix can open a
/// directory to sync it.
///
/// # Errors
///
/// The directory cannot be opened or synced.
pub fn sync_dir(dir: &Path) -> Result<(), PortError> {
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|handle| handle.sync_all())
        .map_err(io_error(dir))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Moves `from` to `to`, replacing `to`. Where the two lie on different file systems, which a
/// rename cannot cross, `from` is copied beside `to`, synced and renamed into place, then
/// removed; run again after an interruption, it does the same.
///
/// # Errors
///
/// The file cannot be renamed, copied or removed.
pub fn move_into_place(from: &Path, to: &Path) -> Result<(), PortError> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            let beside = to.with_file_name(format!(
                ".{}.loft-moving",
                to.file_name().unwrap_or_default().to_string_lossy()
            ));
            let bytes = fs::read(from).map_err(io_error(from))?;
            write_synced(&beside, &bytes)?;
            fs::rename(&beside, to).map_err(io_error(to))?;
            fs::remove_file(from).map_err(io_error(from))
        }
        Err(error) => Err(io_error(to)(error)),
    }
}

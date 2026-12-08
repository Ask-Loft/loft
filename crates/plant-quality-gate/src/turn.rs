//! One test step at a time on a machine: the gate holds a lock in the system's temporary
//! directory while its test step runs, so that two gates of a user never run the workspace's
//! tests at once, and the second waits for the first's to end, naming the directory it runs in.
//! The operating system lets the lock go when the step ends or the gate is stopped.

use std::env;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::path::Path;

/// The lock's file in the system's temporary directory.
pub const TESTS_LOCK: &str = "loft-quality-gate-tests.lock";

/// Takes the turn of the test step of the gate that runs from `root`, waiting while another
/// gate holds it, and writing on `err` that it waits and for whom: the lock, which other gates
/// wait for until it is dropped. Where the lock cannot be opened or taken, as where another user
/// made it, the gate runs its tests without it.
///
/// # Errors
///
/// `err` cannot be written.
pub fn take(root: &Path, err: &mut impl Write) -> io::Result<Option<File>> {
    let path = env::temp_dir().join(TESTS_LOCK);
    let Ok(mut file) = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
    else {
        return Ok(None);
    };
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            let mut holder = String::new();
            let _ = file.read_to_string(&mut holder);
            writeln!(
                err,
                "cargo gate: waiting for the tests of another quality gate, in {}",
                holder.trim()
            )?;
            if file.lock().is_err() {
                return Ok(None);
            }
        }
        Err(TryLockError::Error(_)) => return Ok(None),
    }
    let _ = file
        .set_len(0)
        .and_then(|()| file.rewind())
        .and_then(|()| file.write_all(root.display().to_string().as_bytes()));
    Ok(Some(file))
}

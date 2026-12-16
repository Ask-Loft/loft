//! One test step at a time on a machine: the gate holds a lock in the system's temporary
//! directory while its test step runs, so that two gates of a user never run the workspace's
//! tests at once, and the second waits for the first's to end, naming the directory it runs in
//! once the first has named it.
//! The operating system lets the lock go when the step ends or the gate is stopped.

use std::env;
use std::io::{self, Write};
use std::path::Path;

use loft_ports::lock::{self, Locked};

/// The lock's file in the system's temporary directory.
pub const TESTS_LOCK: &str = "loft-quality-gate-tests.lock";

/// Takes the turn of the test step of the gate that runs from `root`, waiting while another
/// gate holds it, and writing on `err` that it waits and for whom: the lock, which other gates
/// wait for until it is dropped. Where the lock cannot be taken, as where another user made its
/// file, the gate runs its tests without it.
///
/// # Errors
///
/// `err` cannot be written.
pub fn take(root: &Path, err: &mut impl Write) -> io::Result<Option<Locked>> {
    let path = env::temp_dir().join(TESTS_LOCK);
    let name = root.display().to_string();
    let mut told = false;
    loop {
        match lock::try_lock_as(&path, name.as_bytes()) {
            Ok(Some(locked)) => return Ok(Some(locked)),
            Ok(None) => {}
            Err(_) => return Ok(None),
        }
        if !told {
            // A holder names itself just after it takes the lock, so a gate may find it unnamed.
            let holder = lock::holder(&path).ok().flatten().unwrap_or_default();
            let holder = String::from_utf8_lossy(&holder);
            let place = match holder.trim() {
                "" => String::new(),
                dir => format!(", in {dir}"),
            };
            writeln!(
                err,
                "cargo gate: waiting for the tests of another quality gate{place}"
            )?;
            told = true;
        }
        // Waits for the holder to let go, then tries again to take the lock by name, which
        // another waiting gate may take first.
        if lock::lock(&path).is_err() {
            return Ok(None);
        }
    }
}

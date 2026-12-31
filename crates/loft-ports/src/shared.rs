//! The directory that `LOFT_CLOCK` names, where the runs of a test share one time: the test
//! writes the time in it, and a run keeps a file in it while it waits, which tells the test the
//! run's process, when the wait ends and which lock it waits for. The Software Plant's
//! `SharedTime` is the test's side of it.
//!
//! `time` holds the nanoseconds since the Unix epoch. A wait's file is `waits/<id>.json`, and
//! the run holds the lock on `waits/<id>.lock` beside it for as long as it waits; the operating
//! system lets that lock go as the run ends, however it ends. It is a file of its own since, on
//! some systems, a locked file cannot be read by another process.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The environment variable that says how time passes for a run.
pub const CLOCK_ENV: &str = "LOFT_CLOCK";

/// The value of [`CLOCK_ENV`] that lets time pass only as the run waits.
pub const PASSING: &str = "passing";

/// What [`CLOCK_ENV`] says.
pub enum Setting {
    /// Nothing, as where it is empty: time passes on its own.
    Unset,
    /// Time passes only as the run waits.
    Passing,
    /// The directory whose time the run shares, by its absolute path.
    Shared(Directory),
    /// Something else, which gives no time.
    Unknown(String),
}

impl Setting {
    /// What the process's environment says.
    pub fn of_process() -> Self {
        let value = std::env::var_os(CLOCK_ENV).unwrap_or_default();
        if value.is_empty() {
            Self::Unset
        } else if value == PASSING {
            Self::Passing
        } else if Path::new(&value).is_absolute() {
            Self::Shared(Directory(value.into()))
        } else {
            Self::Unknown(value.to_string_lossy().into_owned())
        }
    }
}

/// What the directory says of the time.
pub enum Read {
    Time(Duration),
    /// It holds no time.
    Gone,
    /// It could not be read just now, though it holds a file for the time.
    Unread,
}

/// The directory in which the runs share their time.
#[derive(Debug, Clone)]
pub struct Directory(PathBuf);

impl Directory {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The time it holds, since the Unix epoch.
    pub fn read(&self) -> Read {
        match fs::read_to_string(self.0.join("time")) {
            // What is no time says nothing of whether the test ended: only a file that went does.
            Ok(text) => text.parse().map_or(Read::Unread, |nanos| {
                Read::Time(Duration::from_nanos(nanos))
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Read::Gone,
            Err(_) => Read::Unread,
        }
    }

    /// Tells the test that this run waits, until the time `until` or for as long as it takes,
    /// and for which `lock`: for as long as the returned value is held. None where the
    /// directory went, when there is no test to tell.
    pub fn tell(&self, until: Option<Duration>, lock: Option<&Path>) -> Option<Told> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = format!("{}-{number}", process::id());
        let waits = self.0.join("waits");
        let guard = waits.join(format!("{id}.lock"));
        let told = Told {
            file: waits.join(format!("{id}.json")),
            held: File::create(&guard).ok()?,
            guard,
        };
        told.held.lock().ok()?;
        let text = serde_json::json!({
            "process": process::id(),
            "until": until.map(|until| u64::try_from(until.as_nanos()).unwrap_or(u64::MAX)),
            "lock": lock.map(|lock| lock.to_string_lossy()),
        });
        // Written under another name first, so that the test reads the whole of it or nothing.
        let written = waits.join(format!("{id}.next"));
        fs::write(&written, text.to_string()).ok()?;
        fs::rename(&written, &told.file).ok()?;
        Some(told)
    }
}

/// What a run tells of a wait, until it is dropped as the wait ends.
#[derive(Debug)]
pub struct Told {
    file: PathBuf,
    guard: PathBuf,
    held: File,
}

impl Drop for Told {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
        let _ = self.held.unlock();
        let _ = fs::remove_file(&self.guard);
    }
}

/// Tells the test, where the process's environment has it share a time, that this run waits for
/// `lock` until its holder lets it go.
pub fn tell_of_lock(lock: &Path) -> Option<Told> {
    match Setting::of_process() {
        Setting::Shared(directory) => directory.tell(None, Some(lock)),
        _ => None,
    }
}

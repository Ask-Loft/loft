//! A time that the runs of one test share, in a directory that `LOFT_CLOCK` names. The test
//! alone writes the time there, so it stands still until the test moves it. Each run keeps a
//! file there while it waits, which tells the test its process, when the wait ends and which
//! lock it waits for, so that the test knows that a run has come to wait and need not sleep.
//!
//! In the directory, `time` holds the nanoseconds since the Unix epoch. A run that waits keeps
//! `waits/<id>.json`, and holds the lock on `waits/<id>.lock` beside it, which the operating
//! system lets go as the run ends: a wait whose lock is free is over, however its run ended.

use std::cell::Cell;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::{Child, Output};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::Clock;

/// How long a test waits for a run to come to a wait, or to leave one, before it fails. It only
/// ever fails a test: no test passes because it went by.
const LIMIT: Duration = Duration::from_secs(60);

/// How often the test looks at who waits meanwhile.
const AGAIN: Duration = Duration::from_millis(2);

/// The time that the runs of a test share, for as long as this is held.
#[derive(Debug)]
pub struct SharedTime {
    dir: PathBuf,
    now: Cell<Duration>,
}

/// A run that waits, as it told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiting {
    /// The wait itself: no other wait of any run has the same.
    pub id: String,
    /// The process of the run.
    pub process: u32,
    /// The time at which the wait ends, or none where only a lock let go ends it.
    pub until: Option<Duration>,
    /// The lock that another process holds and that the run waits for.
    pub lock: Option<PathBuf>,
}

impl Waiting {
    /// Whether the run waits for the lock on `path`.
    #[must_use]
    pub fn is_for(&self, path: &Path) -> bool {
        let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        self.lock
            .as_deref()
            .is_some_and(|lock| real(lock) == real(path))
    }
}

/// What a run writes of its wait.
#[derive(Deserialize)]
struct Told {
    process: u32,
    until: Option<u64>,
    lock: Option<PathBuf>,
}

impl SharedTime {
    /// The time `epoch`, in seconds since the Unix epoch, held in the new directory `dir`.
    ///
    /// # Panics
    ///
    /// The directory is there already, since it is removed with all it holds as the result is
    /// dropped, or cannot be made or written; or `epoch` lies past the year 2554.
    #[must_use]
    pub fn starting(dir: &Path, epoch: u64) -> Self {
        let dir = std::path::absolute(dir).unwrap();
        fs::create_dir(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
        fs::create_dir(dir.join("waits")).unwrap();
        let time = Self {
            dir,
            now: Cell::new(Duration::from_secs(epoch)),
        };
        time.write();
        time
    }

    /// The scenario whose runs all share this time.
    #[must_use]
    pub fn clock(&self) -> Clock {
        Clock::sharing(&self.dir)
    }

    /// The directory that holds the time.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The time now, since the Unix epoch.
    #[must_use]
    pub fn now(&self) -> Duration {
        self.now.get()
    }

    /// Moves the time on by `length`.
    pub fn advance(&self, length: Duration) {
        self.now.set(self.now() + length);
        self.write();
    }

    /// Moves the time to the end of the wait that ends first, and gives that wait: none, with
    /// the time as it was, where no run waits for the time. It first lets each wait whose end
    /// the time has reached come to its end, so that no such wait is taken for the next.
    pub fn advance_to_next_end(&self) -> Option<Waiting> {
        let now = self.now();
        let next = self.until("each wait whose end has come ends", |waiting| {
            waiting
                .iter()
                .all(|wait| wait.until.is_none_or(|until| until > now))
                .then(|| {
                    let timed = waiting.iter().filter(|wait| wait.until.is_some());
                    timed.min_by_key(|wait| wait.until).cloned()
                })
        })?;
        self.advance(next.until?.saturating_sub(now));
        Some(next)
    }

    /// Every run that waits now.
    ///
    /// # Panics
    ///
    /// A run told of its wait in a form this does not know.
    #[must_use]
    pub fn waiting(&self) -> Vec<Waiting> {
        let Ok(entries) = fs::read_dir(self.dir.join("waits")) else {
            return Vec::new();
        };
        let mut waiting: Vec<_> = entries
            .filter_map(|entry| waiting_in(&entry.ok()?.path()))
            .collect();
        waiting.sort_by(|one, other| one.id.cmp(&other.id));
        waiting
    }

    /// Looks at who waits, again and again, until `found` finds what it looks for.
    ///
    /// # Panics
    ///
    /// It has not found it after a minute of the machine's time, so that a case that never comes
    /// up fails its test, naming `what` was to come and who waits instead.
    pub fn until<T>(&self, what: &str, found: impl Fn(&[Waiting]) -> Option<T>) -> T {
        let began = Instant::now();
        loop {
            let waiting = self.waiting();
            if let Some(found) = found(&waiting) {
                return found;
            }
            assert!(
                began.elapsed() < LIMIT,
                "it never came to pass that {what}; these wait: {waiting:#?}"
            );
            thread::sleep(AGAIN);
        }
    }

    /// What `child` printed, once it has ended.
    ///
    /// # Panics
    ///
    /// It has not ended after a minute of the machine's time, as where it makes a wait that the
    /// test does not expect and so never moves the time to the end of.
    #[must_use]
    pub fn output_of(&self, child: Child) -> Output {
        let what = format!("process {} ends", child.id());
        // Read while it runs: one that prints more than a pipe holds waits until it is read.
        let reading = thread::spawn(move || child.wait_with_output().unwrap());
        self.until(&what, |_| reading.is_finished().then_some(()));
        reading.join().unwrap()
    }

    /// Returns once the run of `process` waits, with its wait.
    pub fn until_waits(&self, process: u32) -> Waiting {
        self.until(&format!("process {process} waits"), |waiting| {
            let mut own = waiting.iter().filter(|wait| wait.process == process);
            own.next().cloned()
        })
    }

    /// Returns once the run of `process` waits for the lock on `path`, with its wait.
    pub fn until_waits_for(&self, process: u32, path: &Path) -> Waiting {
        let what = format!("process {process} waits for the lock on {}", path.display());
        self.until(&what, |waiting| {
            let mut own = waiting.iter().filter(|wait| wait.process == process);
            own.find(|wait| wait.is_for(path)).cloned()
        })
    }

    /// Replaces the time whole, so that a run reads the time before or the time after.
    fn write(&self) {
        let now = u64::try_from(self.now().as_nanos()).expect("no run reads a time past 2554");
        let written = self.dir.join("time.next");
        fs::write(&written, now.to_string()).unwrap();
        fs::rename(&written, self.dir.join("time")).unwrap();
    }
}

impl Drop for SharedTime {
    /// Takes the time away first, by which a run left behind goes on by the system clock.
    fn drop(&mut self) {
        let _ = fs::remove_file(self.dir.join("time"));
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The wait that the file at `path` tells of, where it is one and is not over.
fn waiting_in(path: &Path) -> Option<Waiting> {
    if path.extension()? != "json" {
        return None;
    }
    // A file that went since it was listed tells of a wait that is over.
    let text = fs::read_to_string(path).ok()?;
    let lock = File::open(path.with_extension("lock")).ok()?;
    if !matches!(lock.try_lock_shared(), Err(TryLockError::WouldBlock)) {
        return None;
    }
    let told: Told = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{}: {error}: {text}", path.display()));
    Some(Waiting {
        id: path.file_stem()?.to_string_lossy().into_owned(),
        process: told.process,
        until: told.until.map(Duration::from_nanos),
        lock: told.lock,
    })
}

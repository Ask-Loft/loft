//! The clock simulator: the time each run of the binary under test reads, given through
//! `SOURCE_DATE_EPOCH`, and, through `LOFT_CLOCK`, whether time moves only as the run waits, or
//! which directory holds the time that the runs share.

use std::cell::Cell;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The environment variable through which a run reads its time, in seconds since the Unix epoch.
pub const EPOCH_ENV: &str = "SOURCE_DATE_EPOCH";

/// The environment variable through which a run lets its time pass only as it waits, or shares
/// it with others.
pub const PASSING_ENV: &str = "LOFT_CLOCK";

/// The times of successive runs: fixed, stepping, or the system clock's; and whether, within a
/// run, time passes only as the run waits. Or the one time that all the runs share, which the
/// test moves ([`SharedTime`](crate::SharedTime)).
#[derive(Debug, Clone)]
pub struct Clock {
    next: Cell<Option<u64>>,
    step: u64,
    passing: bool,
    shared: Option<PathBuf>,
}

impl Clock {
    /// Every run at `epoch`.
    #[must_use]
    pub fn fixed(epoch: u64) -> Self {
        Self::stepping(epoch, 0)
    }

    /// The first run at `start`, and each later run `step` seconds after the one before.
    #[must_use]
    pub fn stepping(start: u64, step: u64) -> Self {
        Self {
            next: Cell::new(Some(start)),
            step,
            passing: false,
            shared: None,
        }
    }

    /// No scenario: each run reads the system clock.
    #[must_use]
    pub fn system() -> Self {
        Self {
            next: Cell::new(None),
            step: 0,
            passing: false,
            shared: None,
        }
    }

    /// Every run on the one time that the directory `dir` holds.
    pub(crate) fn sharing(dir: &Path) -> Self {
        Self {
            shared: Some(dir.to_owned()),
            ..Self::system()
        }
    }

    /// The same scenario, in whose runs time passes only as each run waits: a wait returns at once
    /// and moves the run's time on by its length.
    #[must_use]
    pub fn passing(mut self) -> Self {
        self.passing = true;
        self
    }

    /// Whether time passes only as each run waits.
    #[must_use]
    pub fn is_passing(&self) -> bool {
        self.passing
    }

    /// The value of [`EPOCH_ENV`] for the next run, or none, and advances to the run after it.
    #[must_use]
    pub fn next_epoch(&self) -> Option<String> {
        let now = self.next.get()?;
        self.next.set(Some(now + self.step));
        Some(now.to_string())
    }

    /// Gives `command` the time of the next run.
    pub fn apply<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        match self.next_epoch() {
            Some(epoch) => command.env(EPOCH_ENV, epoch),
            None => command.env_remove(EPOCH_ENV),
        };
        let shared = self.shared.as_deref().map(Path::as_os_str);
        match shared.or(self.passing.then_some(OsStr::new("passing"))) {
            Some(clock) => command.env(PASSING_ENV, clock),
            None => command.env_remove(PASSING_ENV),
        }
    }
}

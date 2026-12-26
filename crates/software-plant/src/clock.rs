//! The clock simulator: the time each run of the binary under test reads, given through
//! `SOURCE_DATE_EPOCH`, and, through `LOFT_CLOCK`, whether time moves only as the run waits, or
//! which directory holds the time that the runs share.

use std::cell::Cell;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

/// The environment variable through which a run reads its time, in seconds since the Unix epoch.
pub const EPOCH_ENV: &str = "SOURCE_DATE_EPOCH";

/// The environment variable through which a run lets its time pass only as it waits, or shares
/// it with others.
pub const CLOCK_ENV: &str = "LOFT_CLOCK";

/// The value of [`CLOCK_ENV`] that lets a run's time pass only as it waits.
const PASSING: &str = "passing";

/// The times of successive runs: fixed, stepping, or the system clock's; and whether, within a
/// run, time passes only as the run waits. Or the one time that all the runs share, which the
/// test moves ([`SharedTime`](crate::SharedTime)).
#[derive(Debug, Clone)]
pub struct Clock {
    next: Cell<Option<u64>>,
    step: u64,
    /// What `LOFT_CLOCK` is set to, where it is.
    variable: Option<OsString>,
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
            variable: None,
        }
    }

    /// No scenario: each run reads the system clock.
    #[must_use]
    pub fn system() -> Self {
        Self {
            next: Cell::new(None),
            step: 0,
            variable: None,
        }
    }

    /// Every run on the one time that the directory `dir` holds.
    pub(crate) fn sharing(dir: &Path) -> Self {
        Self {
            variable: Some(dir.into()),
            ..Self::system()
        }
    }

    /// The same scenario, in whose runs time passes only as each run waits: a wait returns at once
    /// and moves the run's time on by its length.
    ///
    /// # Panics
    ///
    /// The runs of the scenario share one time, which the test alone moves.
    #[must_use]
    pub fn passing(mut self) -> Self {
        assert!(
            self.is_passing() || self.variable.is_none(),
            "the time that runs share does not pass as one of them waits"
        );
        self.variable = Some(PASSING.into());
        self
    }

    /// Whether time passes only as each run waits.
    #[must_use]
    pub fn is_passing(&self) -> bool {
        self.variable.as_deref() == Some(OsStr::new(PASSING))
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
        match &self.variable {
            Some(clock) => command.env(CLOCK_ENV, clock),
            None => command.env_remove(CLOCK_ENV),
        }
    }
}

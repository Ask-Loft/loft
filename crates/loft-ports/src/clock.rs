//! The clock port: the time now, in whole seconds since the Unix epoch, from
//! `SOURCE_DATE_EPOCH` when it is set and from the system clock otherwise; and the waits a
//! command makes. Where `LOFT_CLOCK=passing` is set, as the Software Plant's clock simulator sets
//! it, a wait returns at once and the time moves on by its length instead. Where `LOFT_CLOCK` is
//! the absolute path of a directory, the time is the one it holds, which the simulator's test
//! moves and other runs share; a wait then goes on until the test has moved the time to its end.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::PortError;
use crate::shared::{Directory, Read};

/// The environment variable that names the time, for a reproducible run.
pub const EPOCH_ENV: &str = "SOURCE_DATE_EPOCH";

/// The environment variable that lets time pass only as the run waits, when it is `passing`.
pub const PASSING_ENV: &str = "LOFT_CLOCK";

/// The value of [`PASSING_ENV`] that lets time pass only as the run waits.
pub const PASSING: &str = "passing";

/// How often a run whose time is shared looks whether a wait has come to its end. It decides
/// only how soon the run goes on, never whether.
const LOOK: Duration = Duration::from_millis(2);

/// Where a command learns the time, and how it waits.
pub trait Clock {
    /// The time now, in whole seconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// The time cannot be read.
    fn now(&self) -> Result<u64, PortError>;

    /// How long has passed since the clock was made: a reading that never goes back, by which a
    /// command measures a wait.
    fn elapsed(&self) -> Duration;

    /// Waits for `length`.
    fn wait(&self, length: Duration);

    /// Waits for `length` before the command tries again for the lock on `path`, which another
    /// holds: a wait as any other, which a clock may tell of.
    fn wait_for_lock(&self, path: &Path, length: Duration);
}

/// The system clock, unless an epoch is given; time passes on its own, unless it passes only as
/// the clock waits or is shared.
#[derive(Debug, Clone)]
pub struct SystemClock {
    epoch: Option<OsString>,
    passing: bool,
    made: Instant,
    made_at: SystemTime,
    /// How long the clock has waited, where time passes only as it waits; shared by its clones,
    /// which are one clock.
    waited: Arc<Mutex<Duration>>,
    /// The time that the run shares with others, where it does; one for all its clones.
    shared: Option<Arc<Shared>>,
}

/// A time that other runs share. A run that has read it goes on by the system clock, from the
/// last time it read, once the directory that held it is gone.
#[derive(Debug)]
struct Shared {
    directory: Directory,
    seen: Mutex<Seen>,
}

/// What a run has seen of a shared time.
#[derive(Debug, Default)]
struct Seen {
    first: Option<Duration>,
    last: Duration,
    gone: Option<Instant>,
}

impl Shared {
    fn new(directory: Directory) -> Self {
        let shared = Self {
            directory,
            seen: Mutex::default(),
        };
        shared.look();
        shared
    }

    /// The first time that the run read and the time now, since the Unix epoch: none where the
    /// directory has held no time yet.
    fn look(&self) -> Option<(Duration, Duration)> {
        let mut seen = held(&self.seen);
        if seen.gone.is_none() {
            match self.directory.read() {
                Read::Time(time) => {
                    seen.first.get_or_insert(time);
                    seen.last = time;
                }
                Read::Gone if seen.first.is_some() => seen.gone = Some(Instant::now()),
                Read::Gone | Read::Unread => {}
            }
        }
        let since = seen.gone.map_or(Duration::ZERO, |gone| gone.elapsed());
        Some((seen.first?, seen.last + since))
    }

    /// The time now, in whole seconds since the Unix epoch.
    fn now(&self) -> Result<u64, PortError> {
        let read = self.look().map(|(_, now)| now.as_secs());
        read.ok_or_else(|| PortError::SharedTime(self.directory.path().to_owned()))
    }

    /// Waits until the time has moved on by `length`, telling the test meanwhile that it does
    /// and for which `lock`; none where the directory has held no time yet.
    fn wait(&self, length: Duration, lock: Option<&Path>) -> Option<()> {
        let (_, began) = self.look()?;
        if length.is_zero() {
            return Some(());
        }
        let until = began + length;
        let _told = self.directory.tell(Some(until), lock);
        loop {
            let left = until.saturating_sub(self.look()?.1);
            if left.is_zero() {
                return Some(());
            }
            let gone = held(&self.seen).gone.is_some();
            thread::sleep(if gone { left } else { LOOK });
        }
    }
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::with_epoch(None::<OsString>)
    }
}

impl SystemClock {
    /// The clock as the process's environment sets it.
    #[must_use]
    pub fn from_env() -> Self {
        let passing = std::env::var_os(PASSING_ENV).is_some_and(|value| value == PASSING);
        let clock = Self::with_epoch(std::env::var_os(EPOCH_ENV)).passing_if(passing);
        match Directory::of_process() {
            Some(directory) => clock.sharing(directory.clone()),
            None => clock,
        }
    }

    /// The clock with `SOURCE_DATE_EPOCH` set to `epoch`, or unset, whose time passes on its own.
    #[must_use]
    pub fn with_epoch(epoch: Option<impl Into<OsString>>) -> Self {
        Self {
            epoch: epoch.map(Into::into),
            passing: false,
            made: Instant::now(),
            made_at: SystemTime::now(),
            waited: Arc::new(Mutex::new(Duration::ZERO)),
            shared: None,
        }
    }

    /// The same clock, whose time passes only as it waits where `passing` holds.
    #[must_use]
    pub fn passing_if(mut self, passing: bool) -> Self {
        self.passing = passing;
        self
    }

    /// The clock of a run that shares the time which the directory at `path` holds, as
    /// `LOFT_CLOCK` names it.
    #[must_use]
    pub fn shared_in(path: &Path) -> Self {
        Self::default().sharing(Directory::new(PathBuf::from(path)))
    }

    fn sharing(mut self, directory: Directory) -> Self {
        self.shared = Some(Arc::new(Shared::new(directory)));
        self
    }

    fn waited(&self) -> Duration {
        *held(&self.waited)
    }

    fn pause(&self, length: Duration, lock: Option<&Path>) {
        let shared = self.shared.as_ref();
        if shared.is_some_and(|shared| shared.wait(length, lock).is_some()) {
            return;
        }
        if self.passing {
            *held(&self.waited) += length;
        } else {
            thread::sleep(length);
        }
    }

    /// The system time the clock reads: when it was made, where time passes only as it waits.
    fn clock_time(&self) -> SystemTime {
        if self.passing {
            self.made_at
        } else {
            SystemTime::now()
        }
    }

    fn epoch(&self) -> Result<u64, PortError> {
        match &self.epoch {
            Some(epoch) => epoch
                .to_str()
                .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|text| text.parse().ok())
                .ok_or_else(|| PortError::Epoch(epoch.to_string_lossy().into_owned())),
            None => Ok(self
                .clock_time()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| PortError::Epoch("a system time before 1970".to_owned()))?
                .as_secs()),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Result<u64, PortError> {
        if let Some(shared) = &self.shared {
            return shared.now();
        }
        let epoch = self.epoch()?;
        Ok(if self.passing {
            epoch + self.waited().as_secs()
        } else {
            epoch
        })
    }

    fn elapsed(&self) -> Duration {
        if let Some((first, now)) = self.shared.as_ref().and_then(|shared| shared.look()) {
            now.saturating_sub(first)
        } else if self.passing {
            self.waited()
        } else {
            self.made.elapsed()
        }
    }

    fn wait(&self, length: Duration) {
        self.pause(length, None);
    }

    fn wait_for_lock(&self, path: &Path, length: Duration) {
        self.pause(length, Some(path));
    }
}

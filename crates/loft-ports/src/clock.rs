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
use crate::shared::{self, Directory, Read, Setting};

/// The environment variable that names the time, for a reproducible run.
pub const EPOCH_ENV: &str = "SOURCE_DATE_EPOCH";

/// The environment variable that lets time pass only as the run waits, when it is `passing`, or
/// names the directory whose time the run shares.
pub const PASSING_ENV: &str = shared::CLOCK_ENV;

/// The value of [`PASSING_ENV`] that lets time pass only as the run waits.
pub const PASSING: &str = shared::PASSING;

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
    fn wait_for_lock(&self, path: &Path, length: Duration) {
        let _ = path;
        self.wait(length);
    }
}

/// The system clock, unless an epoch is given; time passes on its own, unless it passes only as
/// the clock waits or is shared.
#[derive(Debug, Clone)]
pub struct SystemClock {
    epoch: Option<OsString>,
    made: Instant,
    flow: Flow,
}

/// How time passes for a clock and its clones, which are one clock.
#[derive(Debug, Clone)]
enum Flow {
    /// On its own.
    System,
    /// Only as the clock waits: when it was made, and how long it has waited since.
    Passing {
        made_at: SystemTime,
        waited: Arc<Mutex<Duration>>,
    },
    /// As the test moves it that shares it with this run and others.
    Shared(Arc<Shared>),
    /// Not at all: `LOFT_CLOCK` is set to this, which says nothing of the time.
    Unknown(String),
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

/// A shared time as a run sees it at one moment, since the Unix epoch.
struct Look {
    first: Duration,
    now: Duration,
    /// Whether the time passes by the system clock, since the directory went.
    gone: bool,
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

    /// The time now, in whole seconds since the Unix epoch, refused where the directory has held
    /// none yet.
    fn now(&self) -> Result<u64, PortError> {
        let look = self.look().map(|look| look.now.as_secs());
        look.ok_or_else(|| PortError::SharedTime(self.directory.path().to_owned()))
    }

    /// The time as the run sees it now: none where the directory has held no time yet.
    fn look(&self) -> Option<Look> {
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
        Some(Look {
            first: seen.first?,
            now: seen.last + seen.gone.map_or(Duration::ZERO, |gone| gone.elapsed()),
            gone: seen.gone.is_some(),
        })
    }

    /// Waits until the time has moved on by `length`, telling the test meanwhile that it does
    /// and for which `lock`. Where the directory has held no time yet it waits by the system
    /// clock: [`SystemClock::check`] refuses such a run.
    fn wait(&self, length: Duration, lock: Option<&Path>) {
        let Some(began) = self.look() else {
            thread::sleep(length);
            return;
        };
        let until = began.now + length;
        let mut told = None;
        while let Some(look) = self.look().filter(|look| look.now < until) {
            if told.is_none() {
                told = self.directory.tell(Some(until), lock);
            }
            thread::sleep(if look.gone {
                until.saturating_sub(look.now)
            } else {
                LOOK
            });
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
        let clock = Self::with_epoch(std::env::var_os(EPOCH_ENV));
        match Setting::of_process() {
            Setting::Unset => clock,
            Setting::Passing => clock.passing_if(true),
            Setting::Shared(directory) => clock.sharing(directory),
            Setting::Unknown(value) => Self {
                flow: Flow::Unknown(value),
                ..clock
            },
        }
    }

    /// Whether the clock can give the time, asked before a command that may only wait: a clock
    /// that cannot measures and waits by the system clock.
    ///
    /// # Errors
    ///
    /// `LOFT_CLOCK` names a directory that holds no time, or is set to neither `passing` nor an
    /// absolute path.
    pub fn check(&self) -> Result<(), PortError> {
        match &self.flow {
            Flow::System | Flow::Passing { .. } => Ok(()),
            Flow::Shared(shared) => shared.now().map(|_| ()),
            Flow::Unknown(value) => Err(PortError::ClockValue(value.clone())),
        }
    }

    /// The clock with `SOURCE_DATE_EPOCH` set to `epoch`, or unset, whose time passes on its own.
    #[must_use]
    pub fn with_epoch(epoch: Option<impl Into<OsString>>) -> Self {
        Self {
            epoch: epoch.map(Into::into),
            made: Instant::now(),
            flow: Flow::System,
        }
    }

    /// The same clock, whose time passes only as it waits where `passing` holds, and on its own
    /// otherwise. A clock that passes already keeps its time, and one that shares its time goes on
    /// sharing it.
    #[must_use]
    pub fn passing_if(mut self, passing: bool) -> Self {
        match (passing, &self.flow) {
            (true, Flow::System) => {
                self.flow = Flow::Passing {
                    made_at: SystemTime::now(),
                    waited: Arc::default(),
                }
            }
            (false, Flow::Passing { .. }) => self.flow = Flow::System,
            _ => {}
        }
        self
    }

    /// The clock of a run that shares the time which the directory at `path` holds, as
    /// `LOFT_CLOCK` names it.
    #[must_use]
    pub fn shared_in(path: &Path) -> Self {
        Self::default().sharing(Directory::new(PathBuf::from(path)))
    }

    fn sharing(mut self, directory: Directory) -> Self {
        self.flow = Flow::Shared(Arc::new(Shared::new(directory)));
        self
    }

    fn pause(&self, length: Duration, lock: Option<&Path>) {
        match &self.flow {
            Flow::System | Flow::Unknown(_) => thread::sleep(length),
            Flow::Passing { waited, .. } => *held(waited) += length,
            Flow::Shared(shared) => shared.wait(length, lock),
        }
    }

    /// The epoch given, or else the seconds since the Unix epoch at `system`.
    fn epoch(&self, system: SystemTime) -> Result<u64, PortError> {
        match &self.epoch {
            Some(epoch) => epoch
                .to_str()
                .filter(|text| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|text| text.parse().ok())
                .ok_or_else(|| PortError::Epoch(epoch.to_string_lossy().into_owned())),
            None => Ok(system
                .duration_since(UNIX_EPOCH)
                .map_err(|_| PortError::Epoch("a system time before 1970".to_owned()))?
                .as_secs()),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Result<u64, PortError> {
        match &self.flow {
            Flow::System => self.epoch(SystemTime::now()),
            Flow::Passing { made_at, waited } => Ok(self.epoch(*made_at)? + held(waited).as_secs()),
            Flow::Shared(shared) => shared.now(),
            Flow::Unknown(value) => Err(PortError::ClockValue(value.clone())),
        }
    }

    fn elapsed(&self) -> Duration {
        match &self.flow {
            Flow::System | Flow::Unknown(_) => self.made.elapsed(),
            Flow::Passing { waited, .. } => *held(waited),
            Flow::Shared(shared) => shared.look().map_or_else(
                || self.made.elapsed(),
                |look| look.now.saturating_sub(look.first),
            ),
        }
    }

    fn wait(&self, length: Duration) {
        self.pause(length, None);
    }

    fn wait_for_lock(&self, path: &Path, length: Duration) {
        self.pause(length, Some(path));
    }
}

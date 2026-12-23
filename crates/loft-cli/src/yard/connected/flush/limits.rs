//! What every address of one run shares: the clock, how long each request waits for its answer,
//! and the time past which the run makes no request.

use std::time::Duration;

use loft_ports::clock::Clock;

/// How long a run makes requests, over every address it sends to: after it, the run ends once the
/// one on its way is settled.
pub(super) const MOST_TIME: Duration = Duration::from_mins(5);

pub(super) struct Limits<'a> {
    clock: &'a dyn Clock,
    wait: Duration,
    /// The time, as the clock counts it, past which the run makes no request.
    until: Duration,
}

impl<'a> Limits<'a> {
    /// The limits of a run that starts now by `clock` and waits at most `wait` for each answer.
    pub fn new(clock: &'a dyn Clock, wait: Duration) -> Self {
        Self {
            clock,
            wait,
            until: clock.elapsed().saturating_add(MOST_TIME),
        }
    }

    /// Whether the run may still make a request.
    pub fn has_time(&self) -> bool {
        self.clock.elapsed() < self.until
    }

    /// The most the run waits for each answer.
    pub fn wait(&self) -> Duration {
        self.wait
    }

    /// The time now, in seconds since the Unix epoch.
    pub fn now(&self) -> u64 {
        self.clock.now().unwrap_or_default()
    }
}

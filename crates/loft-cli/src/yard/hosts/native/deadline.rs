//! The time a hook has: each of its waits ends by one moment, on the clock that never goes back.

use std::path::Path;
use std::time::Duration;

use loft_ports::clock::Clock as _;
use loft_ports::lock::{self, Locked};

/// How often a hook tries again for a lock another holds.
const AGAIN: Duration = Duration::from_millis(10);

/// How long the hook's clock has run, for work that checks its own deadline.
pub fn elapsed() -> Duration {
    crate::yard::clock().elapsed()
}

/// The time `long` from now, by which something must end.
pub fn within(long: Duration) -> Duration {
    elapsed() + long
}

/// The time left until `until`.
pub fn left(until: Duration) -> Duration {
    until.saturating_sub(elapsed())
}

/// The lock on `path`, tried once and then again up to `until`: none where another holds it all
/// that while, or where it cannot be had at all.
pub fn taken(path: &Path, until: Duration) -> Option<Locked> {
    loop {
        if let Some(locked) = lock::try_lock(path).ok()? {
            return Some(locked);
        }
        let left = left(until);
        if left.is_zero() {
            return None;
        }
        crate::yard::clock().wait_for_lock(path, AGAIN.min(left));
    }
}

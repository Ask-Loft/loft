//! The clock port: whole seconds since the Unix epoch, from `SOURCE_DATE_EPOCH` when it is set.

use std::cell::Cell;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use loft_ports::PortError;
use loft_ports::clock::{Clock, PASSING, PASSING_ENV, SystemClock};
use software_plant::SharedTime;

use crate::common::Scratch;

#[test]
fn a_given_epoch_is_the_time() {
    assert_eq!(
        SystemClock::with_epoch(Some("1700000000")).now().unwrap(),
        1_700_000_000
    );
}

#[test]
fn an_epoch_that_is_not_whole_seconds_is_refused() {
    for epoch in ["", "1.5", "-1", "soon"] {
        let error = SystemClock::with_epoch(Some(epoch)).now().unwrap_err();
        assert!(matches!(error, PortError::Epoch(_)), "{epoch:?}: {error}");
    }
}

#[test]
fn without_an_epoch_the_time_is_the_system_s() {
    let seconds = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    let before = seconds();
    let now = SystemClock::with_epoch(None::<&str>).now().unwrap();
    assert!((before..=seconds()).contains(&now));
}

/// The scenarios of the waiting contract, each run against the real clock and the simulator: the
/// port's clock for a run of each, as the run's environment would make it. The `shared` time is
/// one that the test moves as the run waits.
fn waiting_clocks(shared: &SharedTime) -> [(&'static str, SystemClock, Option<&SharedTime>); 3] {
    let made = |scenario: &software_plant::Clock| {
        SystemClock::with_epoch(scenario.next_epoch()).passing_if(scenario.is_passing())
    };
    [
        (
            "the real clock",
            made(&software_plant::Clock::system()),
            None,
        ),
        (
            "a passing time",
            made(&software_plant::Clock::fixed(1_700_000_000).passing()),
            None,
        ),
        (
            "a shared time",
            SystemClock::shared_in(shared.dir()),
            Some(shared),
        ),
    ]
}

#[test]
fn a_wait_moves_the_time_on_by_at_least_its_length_on_the_real_clock_as_on_the_simulator() {
    let scratch = Scratch::new();
    let shared = SharedTime::starting(&scratch.0.join("clock"), 1_700_000_000);
    for (name, clock, moved) in waiting_clocks(&shared) {
        let (before, elapsed) = (clock.now().unwrap(), clock.elapsed());
        thread::scope(|scope| {
            scope.spawn(|| clock.wait(Duration::from_secs(1)));
            if let Some(time) = moved {
                time.until_waits(std::process::id());
                time.advance_to_next_end();
            }
        });
        assert!(
            clock.now().unwrap() > before,
            "{name}: the time did not move"
        );
        assert!(
            clock.elapsed() >= elapsed + Duration::from_secs(1),
            "{name}: less than the wait passed"
        );
    }
}

#[test]
fn where_time_passes_a_wait_returns_at_once_and_moves_the_time_on_by_its_length() {
    let clock = SystemClock::with_epoch(Some("1700000000")).passing_if(true);
    let started = Instant::now();
    clock.wait(Duration::from_secs(540));
    clock.wait(Duration::from_millis(500));
    clock.wait(Duration::from_millis(500));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(clock.elapsed(), Duration::from_secs(541));
    assert_eq!(clock.now().unwrap(), 1_700_000_541);
}

#[test]
fn where_time_passes_the_time_moves_only_as_the_clock_waits() {
    let clock = SystemClock::with_epoch(Some("1700000000")).passing_if(true);
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(clock.now().unwrap(), 1_700_000_000);
    assert_eq!(clock.elapsed(), Duration::ZERO);
    let without_epoch = SystemClock::with_epoch(None::<&str>).passing_if(true);
    let first = without_epoch.now().unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(without_epoch.now().unwrap(), first);
}

#[test]
fn a_clone_of_a_clock_is_the_same_clock() {
    let clock = SystemClock::with_epoch(Some("100")).passing_if(true);
    clock.clone().wait(Duration::from_secs(60));
    assert_eq!(clock.now().unwrap(), 160);
}

#[test]
fn a_clock_whose_time_passes_is_switched_off_and_keeps_its_time_where_it_is_switched_on_again() {
    let clock = SystemClock::with_epoch(Some("100")).passing_if(true);
    clock.wait(Duration::from_secs(10));
    let again = clock.clone().passing_if(true);
    assert_eq!(again.now().unwrap(), 110);
    again.wait(Duration::from_secs(10));
    assert_eq!(
        clock.now().unwrap(),
        120,
        "a clone switched on again is the same clock"
    );
    let off = clock.passing_if(false);
    let began = Instant::now();
    off.wait(Duration::from_millis(50));
    assert!(began.elapsed() >= Duration::from_millis(50));
    assert_eq!(off.now().unwrap(), 100);
    assert_eq!(off.passing_if(true).now().unwrap(), 120);
}

#[test]
fn a_clock_of_another_make_waits_for_a_lock_as_it_waits() {
    /// A clock that has only what the port asks of every clock.
    struct Counted(Cell<Duration>);
    impl Clock for Counted {
        fn now(&self) -> Result<u64, PortError> {
            Ok(self.0.get().as_secs())
        }
        fn elapsed(&self) -> Duration {
            self.0.get()
        }
        fn wait(&self, length: Duration) {
            self.0.set(self.0.get() + length);
        }
    }
    let clock = Counted(Cell::default());
    clock.wait_for_lock(Path::new("its.lock"), Duration::from_secs(3));
    assert_eq!(clock.now().unwrap(), 3);
}

#[test]
fn the_simulator_sets_the_variable_and_the_value_that_the_port_reads() {
    let mut run = Command::new("loft");
    software_plant::Clock::system().passing().apply(&mut run);
    let set = run.get_envs().find(|(name, _)| *name == PASSING_ENV);
    assert_eq!(set.unwrap().1, Some(OsStr::new(PASSING)));
}

//! The clock simulator gives each run the time its scenario names.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;

use software_plant::clock::{CLOCK_ENV, EPOCH_ENV};

use crate::toolchain::scratch;
use software_plant::{Clock, SharedTime};

fn epoch_of(command: &Command) -> Option<String> {
    command
        .get_envs()
        .find(|(name, _)| *name == EPOCH_ENV)
        .and_then(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
}

#[test]
fn a_fixed_scenario_gives_every_run_the_same_epoch() {
    let clock = Clock::fixed(1_700_000_000);
    for _ in 0..3 {
        let mut command = Command::new("loft");
        clock.apply(&mut command);
        assert_eq!(epoch_of(&command).as_deref(), Some("1700000000"));
    }
}

#[test]
fn a_stepping_scenario_advances_the_epoch_by_its_step_on_each_run() {
    let clock = Clock::stepping(100, 60);
    let epochs: Vec<_> = (0..3).map(|_| clock.next_epoch()).collect();
    assert_eq!(
        epochs,
        [Some("100".into()), Some("160".into()), Some("220".into())]
    );
}

#[test]
fn a_run_outside_any_scenario_leaves_the_epoch_unset() {
    let mut command = Command::new("loft");
    command.env(EPOCH_ENV, "5");
    Clock::system().apply(&mut command);
    assert_eq!(epoch_of(&command), None);
}

fn loft_clock_of(command: &Command) -> Option<String> {
    command
        .get_envs()
        .find(|(name, _)| *name == CLOCK_ENV)
        .and_then(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
}

#[test]
fn a_scenario_whose_time_passes_sets_loft_clock_and_one_neither_passing_nor_shared_leaves_it_unset()
{
    for (clock, expected) in [
        (Clock::fixed(100).passing(), Some("passing")),
        (Clock::stepping(100, 60).passing(), Some("passing")),
        (Clock::fixed(100), None),
        (Clock::system(), None),
    ] {
        for _ in 0..2 {
            let mut command = Command::new("loft");
            command.env(CLOCK_ENV, "passing");
            clock.apply(&mut command);
            assert_eq!(loft_clock_of(&command).as_deref(), expected);
        }
    }
    let mut command = Command::new("loft");
    Clock::fixed(100).passing().apply(&mut command);
    assert_eq!(epoch_of(&command).as_deref(), Some("100"));
}

#[test]
fn a_scenario_whose_time_is_shared_sets_loft_clock_to_its_directory_and_no_epoch() {
    let scratch = scratch("shared-time");
    let dir = scratch.join("clock");
    let time = SharedTime::starting(&dir, 100);
    let clock = time.clock();
    for _ in 0..2 {
        let mut command = Command::new("loft");
        command.env(EPOCH_ENV, "5");
        clock.apply(&mut command);
        assert!(dir.is_absolute());
        assert_eq!(loft_clock_of(&command), dir.to_str().map(str::to_owned));
        assert_eq!(epoch_of(&command), None);
    }
    drop(time);
    assert!(!dir.exists(), "the directory outlives its test");
}

#[test]
fn a_shared_time_refuses_a_directory_that_is_there_and_leaves_what_it_holds() {
    let dir = scratch("shared-time-there");
    std::fs::write(dir.join("kept"), "").unwrap();
    assert!(catch_unwind(|| SharedTime::starting(&dir, 100).now()).is_err());
    assert!(dir.join("kept").is_file());
}

#[test]
fn a_shared_time_is_never_one_that_no_run_could_read() {
    let scratch = scratch("shared-time-far");
    let dir = scratch.join("clock");
    assert!(
        catch_unwind(|| SharedTime::starting(&dir, u64::MAX / 1_000_000_000 + 1).now()).is_err()
    );
    let last = SharedTime::starting(&dir, u64::MAX / 1_000_000_000);
    assert_eq!(last.now().as_secs(), u64::MAX / 1_000_000_000);
}

#[test]
fn a_scenario_whose_time_is_shared_refuses_to_pass_as_a_run_waits() {
    let scratch = scratch("shared-time-passing");
    let dir = scratch.join("clock");
    let time = SharedTime::starting(&dir, 100);
    let passing = catch_unwind(AssertUnwindSafe(|| time.clock().passing().is_passing()));
    assert!(passing.is_err());
}

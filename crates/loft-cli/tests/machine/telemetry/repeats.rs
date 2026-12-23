//! The harness that keeps a busy machine from failing a test that expects an event: a run that
//! lasted as long as the network client's time limit and left nothing is made again, a small
//! number of times, and no other run is.

use std::cell::Cell;
use std::thread;

use crate::common::telemetry::{LIMIT, RUNS, until_received};

/// The runs made until something was received, where each run lasts the time limit if `slow` and
/// something is received from run `answered` on.
fn runs(slow: bool, answered: usize) -> (usize, bool) {
    let made = Cell::new(0);
    let received = until_received(
        || {
            made.set(made.get() + 1);
            if slow {
                thread::sleep(LIMIT);
            }
            made.get() >= answered
        },
        |received| *received,
    );
    (made.get(), received)
}

#[test]
fn a_run_that_reached_the_time_limit_and_left_nothing_is_made_again() {
    assert_eq!(runs(true, 2), (2, true));
}

#[test]
fn a_run_that_left_something_is_made_once() {
    assert_eq!(runs(true, 1), (1, true));
}

#[test]
fn a_run_that_ended_before_the_time_limit_and_left_nothing_is_not_made_again() {
    assert_eq!(runs(false, 2), (1, false));
}

#[test]
fn a_command_that_never_sends_is_given_up_after_a_small_number_of_runs() {
    assert_eq!(runs(true, usize::MAX), (RUNS, false));
}

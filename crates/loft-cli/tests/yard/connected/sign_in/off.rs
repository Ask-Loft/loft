//! What keeps connected mode off: a write puts no entry in the outbox, for each reason.

use std::fs;

use software_plant::git::{Call, YardCall};

use super::commands::{Bench, REASONS, input};
use super::{remote, set, signed_in};
use crate::common::stderr;
use crate::common::yard::{BRANCH, Yard};
use crate::yard::connected::mode::{STAGE_BATCH, entries, outbox, write_directly};

#[test]
fn a_write_puts_no_entry_for_any_reason_that_keeps_connected_mode_off() {
    let yard = Yard::new();
    yard.write("s1", "[]", &[]);
    let batch = input(&yard, STAGE_BATCH);
    let bench = Bench::new(yard, &["write", "--session", "s1", "--input", &batch]);
    for reason in REASONS {
        let (gave, _) = bench.run(reason);
        assert_eq!(gave.code, Some(0), "{}", reason.name);
        assert_eq!(gave.stderr, "", "{}", reason.name);
        assert!(!outbox(&bench.yard).exists(), "{}", reason.name);
    }
    assert_eq!(bench.remote.requests().len(), 0);
}

#[test]
fn a_git_that_fails_on_its_configuration_keeps_connected_mode_off_and_the_write_whole() {
    let remote = remote();
    let mut yard = set(signed_in(&remote), "true");
    yard.git = yard
        .git
        .failing(Call::Yard(YardCall::Flag), 128, "fatal: broken\n")
        .failing(Call::Yard(YardCall::Config), 128, "fatal: broken\n");
    let output = write_directly(&yard, STAGE_BATCH, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert_eq!(entries(&yard).len(), 0);
    let stages = fs::read_dir(yard.folder(BRANCH)).unwrap();
    assert!(stages.count() > 1, "the stage is written");
}

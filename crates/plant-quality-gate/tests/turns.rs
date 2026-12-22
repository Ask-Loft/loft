//! One quality gate of a user runs its test step at a time on a machine: a second waits for the
//! first's test step to end, naming the directory the first runs in once the first has named it.
//! A test step that fails, or
//! whose gate is stopped, holds back no other, and a dry run waits for none.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use loft_ports::lock::{self, Locked};
use plant_quality_gate::TESTS_LOCK;
use software_plant::GitScenario;
use software_plant::toolchain::ToolReply;

use crate::fixture::{Fixture, passing, stderr};

/// How long a test lets a gate run before it fails the test.
const PATIENCE: Duration = Duration::from_secs(60);

/// What a gate that waits writes.
const WAITING: &str = "cargo gate: waiting for the tests of another quality gate";

/// The test step's command, as the gate writes it before running it.
const TESTS: &str = "==> cargo nextest run --workspace";

/// The lock of the test step in the fixture's temporary directory, held by this process as a gate
/// running from `holder` holds it.
fn hold(fixture: &Fixture, holder: &str) -> Locked {
    lock::try_lock_as(&fixture.tmp.join(TESTS_LOCK), holder.as_bytes())
        .unwrap()
        .unwrap()
}

/// Starts `command`, its standard error written to `log`.
fn start(mut command: Command, log: &Path) -> Child {
    command
        .stdout(Stdio::null())
        .stderr(File::create(log).unwrap())
        .spawn()
        .unwrap()
}

/// Waits until `log` holds `text`, and fails the test after [`PATIENCE`].
fn wait_for(log: &Path, text: &str) {
    let started = Instant::now();
    while !fs::read_to_string(log).unwrap_or_default().contains(text) {
        assert!(
            started.elapsed() < PATIENCE,
            "`{text}` never came: {}",
            fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Waits for `child` to end, and fails the test after [`PATIENCE`].
fn finish(child: &mut Child) -> i32 {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code().unwrap_or(-1);
        }
        if started.elapsed() > PATIENCE {
            child.kill().unwrap();
            panic!("the gate never ended");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_second_gate_waits_for_the_first_s_tests_naming_its_directory_and_then_runs_its_own() {
    let fixture = Fixture::new("turn-wait", &GitScenario::clean_on("feature"), &passing());
    let held = hold(&fixture, "/elsewhere/repository");
    let log = fixture.tmp.join("second.log");
    let mut second = start(fixture.command(&[], &fixture.root), &log);
    wait_for(&log, &format!("{WAITING}, in /elsewhere/repository\n"));
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !fixture
            .calls_of("cargo")
            .contains(&"nextest run --workspace".to_owned()),
        "the tests ran while the other gate's ran"
    );
    drop(held);
    assert_eq!(finish(&mut second), 0);
    assert!(
        fixture
            .calls_of("cargo")
            .contains(&"nextest run --workspace".to_owned())
    );
    let written = fs::read_to_string(&log).unwrap();
    assert!(
        written.find(WAITING) < written.find(TESTS),
        "it waits before its test step: {written}"
    );
}

#[test]
fn a_gate_that_waits_for_one_that_has_not_named_itself_names_no_directory() {
    let fixture = Fixture::new(
        "turn-unnamed",
        &GitScenario::clean_on("feature"),
        &passing(),
    );
    let held = lock::try_lock(&fixture.tmp.join(TESTS_LOCK))
        .unwrap()
        .unwrap();
    let log = fixture.tmp.join("second.log");
    let mut second = start(fixture.command(&[], &fixture.root), &log);
    wait_for(&log, &format!("{WAITING}\n"));
    drop(held);
    assert_eq!(finish(&mut second), 0);
    assert!(
        !fs::read_to_string(&log).unwrap().contains(", in "),
        "it names no directory"
    );
}

#[test]
fn a_test_step_that_failed_holds_back_no_other_gate() {
    let failing = passing().answering("cargo", &["nextest"], ToolReply::exits(1));
    let first = Fixture::new("turn-failed", &GitScenario::clean_on("feature"), &failing);
    assert_eq!(first.run_at_top(&[]).status.code(), Some(1));
    let output = first.run_at_top(&[]);
    assert!(!stderr(&output).contains(WAITING), "{}", stderr(&output));
}

#[test]
#[cfg(unix)]
fn a_gate_stopped_during_its_test_step_holds_back_no_other_gate() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = Fixture::new(
        "turn-stopped",
        &GitScenario::clean_on("feature"),
        &passing(),
    );
    // A `cargo` whose test step, the call `cargo nextest run --workspace` exactly, runs while the
    // marker exists, which the fixture's scratch directory holds: the test removes it once the
    // gate is stopped, and dropping the fixture removes it whatever the test's end, so the script
    // never outlives the test.
    let blocking = fixture.tmp.join("blocking");
    fs::create_dir_all(&blocking).unwrap();
    let marker = blocking.join("running");
    fs::write(&marker, "").unwrap();
    let cargo = blocking.join("cargo");
    let script = format!(
        "#!/bin/sh\nif [ \"$*\" = 'nextest run --workspace' ]; then \
         while [ -e '{}' ]; do sleep 0.05; done; fi\n",
        marker.display()
    );
    fs::write(&cargo, script).unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let mut first_command = fixture.command(&[], &fixture.root);
    first_command.env("PATH", fixture.search_path(&[blocking]));
    let first_log = fixture.tmp.join("first.log");
    let mut first = start(first_command, &first_log);
    wait_for(&first_log, TESTS);
    let second_log = fixture.tmp.join("second.log");
    let mut second = start(fixture.command(&[], &fixture.root), &second_log);
    wait_for(&second_log, WAITING);
    first.kill().unwrap();
    first.wait().unwrap();
    fs::remove_file(&marker).unwrap();
    assert_eq!(
        finish(&mut second),
        0,
        "{}",
        fs::read_to_string(&second_log).unwrap()
    );
    assert!(
        fixture
            .calls_of("cargo")
            .contains(&"nextest run --workspace".to_owned())
    );
}

#[test]
fn a_dry_run_waits_for_no_other_gate() {
    let fixture = Fixture::new("turn-dry", &GitScenario::clean_on("feature"), &passing());
    let _held = hold(&fixture, "/elsewhere/repository");
    let log = fixture.tmp.join("dry.log");
    let mut dry = start(fixture.command(&["--dry-run"], &fixture.root), &log);
    assert_eq!(finish(&mut dry), 0);
    assert!(!fs::read_to_string(&log).unwrap().contains(WAITING));
}

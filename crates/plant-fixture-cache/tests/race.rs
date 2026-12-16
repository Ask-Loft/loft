//! Test processes that ask at once for one missing entry build it once: each of several copies of
//! this test binary, started together, asks for the same entry, and a build records itself in a
//! log beside the cache.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

use plant_fixture_cache::{Cache, Inputs};

use crate::scratch::Scratch;

/// The variable that names the directory a racing child process uses.
const RACE_DIR: &str = "PLANT_FIXTURE_CACHE_RACE_DIR";

/// The test that each racing process runs: it asks for the entry and records the entry it got.
#[test]
#[ignore = "started by the race test, in processes of its own"]
fn racer() {
    let Some(dir) = env::var_os(RACE_DIR) else {
        return;
    };
    let dir = Path::new(&dir);
    let entry = Cache::at(&dir.join("cache")).entry("race", &Inputs::default(), |built| {
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("builds"))
            .unwrap();
        writeln!(log, "built").unwrap();
        // A slow build, so that the other processes ask while it runs.
        thread::sleep(Duration::from_millis(200));
        fs::write(built.join("fixture"), "built").unwrap();
    });
    assert_eq!(fs::read_to_string(entry.join("fixture")).unwrap(), "built");
}

#[test]
fn of_processes_that_ask_at_once_for_one_missing_entry_exactly_one_runs_the_build_and_each_gets_the_entry()
 {
    let scratch = Scratch::new("race");
    let children: Vec<_> = (0..4)
        .map(|_| {
            Command::new(env::current_exe().unwrap())
                .args(["--exact", "race::racer", "--ignored", "--test-threads", "1"])
                .env(RACE_DIR, scratch.path())
                .spawn()
                .unwrap()
        })
        .collect();
    for mut child in children {
        assert!(
            child.wait().unwrap().success(),
            "each process gets the entry"
        );
    }
    let builds = fs::read_to_string(scratch.path().join("builds")).unwrap();
    assert_eq!(builds.lines().count(), 1, "{builds}");
}

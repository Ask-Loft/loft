//! A build that fails leaves no entry and holds no lock, and what an interrupted build left
//! behind is never given as an entry.

use std::fs;
use std::panic::{self, AssertUnwindSafe};

use plant_fixture_cache::{Cache, Inputs};

use crate::scratch::Scratch;

#[test]
fn after_a_build_that_panics_no_entry_exists_and_the_next_request_builds_the_entry() {
    let scratch = Scratch::new("panic");
    let cache = Cache::at(scratch.path());
    let inputs = Inputs::default().bytes("text", b"one");
    let failed = panic::catch_unwind(AssertUnwindSafe(|| {
        cache.entry("panic", &inputs, |dir| {
            fs::write(dir.join("half"), "written").unwrap();
            panic!("the build fails");
        })
    }));
    assert!(failed.is_err());
    let names: Vec<String> = fs::read_dir(scratch.path().join("panic"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert_eq!(names, Vec::<String>::new(), "no entry is left");
    let entry = cache.entry("panic", &inputs, |dir| {
        fs::write(dir.join("whole"), "written").unwrap();
    });
    assert!(entry.join("whole").is_file());
    assert!(!entry.join("half").exists());
}

#[test]
fn a_directory_that_an_interrupted_build_left_behind_is_never_given_as_an_entry() {
    let scratch = Scratch::new("interrupted");
    let cache = Cache::at(scratch.path());
    let left = scratch.path().join("interrupted").join(".building-1");
    fs::create_dir_all(&left).unwrap();
    fs::write(left.join("half"), "written").unwrap();
    let entry = cache.entry("interrupted", &Inputs::default(), |dir| {
        fs::write(dir.join("whole"), "written").unwrap();
    });
    assert_ne!(entry, left);
    assert!(entry.join("whole").is_file());
    assert!(
        !left.exists(),
        "the builder clears what an interrupted build left"
    );
}

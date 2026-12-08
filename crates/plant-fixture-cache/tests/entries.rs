//! The cache keeps one entry for each name and inputs, builds it once, and keeps only the newest
//! entry of a name.

use std::cell::Cell;
use std::fs;

use plant_fixture_cache::{Cache, Inputs};

use crate::scratch::Scratch;

#[test]
fn two_requests_for_one_name_with_the_same_inputs_build_the_fixture_once_and_give_the_same_entry() {
    let scratch = Scratch::new("once");
    let cache = Cache::at(scratch.path());
    let builds = Cell::new(0);
    let inputs = Inputs::default().bytes("text", b"one");
    let build = |dir: &std::path::Path| {
        builds.set(builds.get() + 1);
        fs::write(dir.join("fixture"), "built").unwrap();
    };
    let first = cache.entry("once", &inputs, build);
    let second = cache.entry("once", &inputs, build);
    assert_eq!(first, second);
    assert_eq!(builds.get(), 1);
    assert_eq!(fs::read_to_string(first.join("fixture")).unwrap(), "built");
}

#[test]
fn a_request_whose_inputs_differ_in_any_byte_gets_an_entry_of_its_own_built_again() {
    let scratch = Scratch::new("differ");
    let cache = Cache::at(scratch.path());
    let builds = Cell::new(0);
    let build = |_: &std::path::Path| builds.set(builds.get() + 1);
    let first = cache.entry("differ", &Inputs::default().bytes("text", b"one"), build);
    let second = cache.entry("differ", &Inputs::default().bytes("text", b"onf"), build);
    assert_ne!(first, second);
    assert_eq!(builds.get(), 2);
}

#[test]
fn a_file_input_is_read_so_that_a_changed_file_gives_a_new_entry() {
    let scratch = Scratch::new("file");
    let source = scratch.path().join("source");
    let cache = Cache::at(&scratch.path().join("cache"));
    fs::write(&source, "one").unwrap();
    let first = cache.entry("file", &Inputs::default().file(&source), |_| {});
    fs::write(&source, "two").unwrap();
    let second = cache.entry("file", &Inputs::default().file(&source), |_| {});
    assert_ne!(first, second);
}

#[test]
fn building_an_entry_removes_the_entries_of_the_same_name_that_other_inputs_gave() {
    let scratch = Scratch::new("newest");
    let cache = Cache::at(scratch.path());
    let old = cache.entry("newest", &Inputs::default().bytes("v", b"1"), |_| {});
    let other = cache.entry("other", &Inputs::default().bytes("v", b"1"), |_| {});
    let new = cache.entry("newest", &Inputs::default().bytes("v", b"2"), |_| {});
    assert!(!old.exists(), "{}", old.display());
    assert!(new.is_dir());
    assert!(other.is_dir(), "another name keeps its entry");
}

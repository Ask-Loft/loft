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
fn a_copy_of_a_file_elsewhere_gives_the_same_entry_as_the_file() {
    let scratch = Scratch::new("copy");
    let cache = Cache::at(&scratch.path().join("cache"));
    for dir in ["here", "there"] {
        fs::create_dir_all(scratch.path().join(dir)).unwrap();
        fs::write(scratch.path().join(dir).join("binary"), "one").unwrap();
    }
    let file = |dir: &str| Inputs::default().file(&scratch.path().join(dir).join("binary"));
    let first = cache.entry("copy", &file("here"), |_| {});
    let second = cache.entry("copy", &file("there"), |_| panic!("built again"));
    assert_eq!(first, second);
}

#[test]
fn a_tree_input_reads_every_file_beneath_its_directory_wherever_the_directory_lies() {
    let scratch = Scratch::new("tree");
    let cache = Cache::at(&scratch.path().join("cache"));
    let write = |dir: &str, text: &str| {
        let nested = scratch.path().join(dir).join("lib");
        fs::create_dir_all(&nested).unwrap();
        fs::write(scratch.path().join(dir).join("top"), "top").unwrap();
        fs::write(nested.join("deep"), text).unwrap();
    };
    let tree = |dir: &str| Inputs::default().tree(&scratch.path().join(dir));
    write("here", "one");
    write("there", "one");
    let first = cache.entry("tree", &tree("here"), |_| {});
    let same = cache.entry("tree", &tree("there"), |_| panic!("built again"));
    write("there", "two");
    let changed = cache.entry("tree", &tree("there"), |_| {});
    assert_eq!(first, same);
    assert_ne!(first, changed);
}

#[cfg(unix)]
#[test]
fn a_tree_input_takes_a_symbolic_link_by_the_path_it_names_and_never_follows_it() {
    use std::os::unix::fs::symlink;
    let scratch = Scratch::new("links");
    let cache = Cache::at(&scratch.path().join("cache"));
    let dir = scratch.path().join("tree");
    fs::create_dir_all(&dir).unwrap();
    symlink("missing", dir.join("dangling")).unwrap();
    symlink(".", dir.join("cycle")).unwrap();
    let named = Inputs::default()
        .bytes("cycle", b".")
        .bytes("dangling", b"missing");
    let tree = cache.entry("links", &Inputs::default().tree(&dir), |_| {});
    let links = cache.entry("links", &named, |_| panic!("built again"));
    assert_eq!(tree, links);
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

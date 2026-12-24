//! Two copies of the branch's position, `git.yaml`, merged as git's merge driver merges them: one
//! copy taken whole, the one saved later.

use yardlog::codec::position::{self, Position};
use yardlog::merge::{Taken, take_position_file};

use crate::common::at;

fn file(head: &str, seconds: u64) -> String {
    let position = Position {
        branch: "feat/x".to_owned(),
        head: head.repeat(40),
        base: "develop".to_owned(),
        merge_base: None,
    };
    position::write(&position, at(seconds))
}

#[test]
fn the_copy_saved_later_is_taken() {
    let (ours, theirs) = (file("a", 100), file("b", 200));
    let taken = take_position_file(ours.as_bytes(), theirs.as_bytes()).unwrap();
    assert_eq!(taken, Taken::Theirs);
    let taken = take_position_file(theirs.as_bytes(), ours.as_bytes()).unwrap();
    assert_eq!(taken, Taken::Ours);
}

#[test]
fn of_two_copies_saved_at_one_time_this_copy_is_taken() {
    let (ours, theirs) = (file("a", 100), file("b", 100));
    let taken = take_position_file(ours.as_bytes(), theirs.as_bytes()).unwrap();
    assert_eq!(taken, Taken::Ours);
}

#[test]
fn a_copy_that_does_not_read_fails_the_merge_naming_it() {
    let ours = file("a", 100);
    let (which, error) = take_position_file(ours.as_bytes(), b"format: [\n").unwrap_err();
    assert_eq!(which, "theirs");
    assert_eq!(error.file, position::FILE);
    assert!(error.error.position.is_some(), "{error}");
}

#[test]
fn a_copy_of_a_format_this_loft_does_not_know_fails_the_merge_naming_it() {
    let theirs = file("b", 100);
    let other = "format: yardgit/2\nbranch: feat/x\n";
    let (which, error) = take_position_file(other.as_bytes(), theirs.as_bytes()).unwrap_err();
    assert_eq!(which, "ours");
    assert!(error.error.message.contains("yardgit/2"), "{error}");
    assert!(error.error.position.is_some(), "{error}");
}

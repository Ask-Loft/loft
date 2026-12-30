//! A file created only where nothing is there yet, and many replaced with one sync for
//! them all.

use std::fs;
use std::path::Path;

use loft_ports::PortError;
use loft_ports::sync::{create_if_absent, replace_all_synced};

use crate::common::Scratch;

#[test]
fn a_file_created_if_absent_is_empty_and_leaves_what_is_there_as_it_is() {
    let scratch = Scratch::new();
    let path = scratch.0.join("mark");
    create_if_absent(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fs::write(&path, "ended").unwrap();
    create_if_absent(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"ended");
    assert_eq!(scratch.snapshot().len(), 1, "nothing else is left");
    assert!(create_if_absent(&scratch.0.join("none/mark")).is_err());
}

/// Replaces the files of the folder `dir` that `files` names, each with its text.
fn replace_all(dir: &Path, files: &[(&str, &str)]) -> Result<(), PortError> {
    let owned = |(name, text): &(&str, &str)| Ok(((*name).to_owned(), text.as_bytes().to_vec()));
    replace_all_synced(dir, files.iter().map(owned))
}

#[test]
fn files_replaced_together_hold_the_new_bytes_and_leave_no_other_file() {
    let scratch = Scratch::new();
    for text in ["first", "second"] {
        replace_all(&scratch.0, &[("a.json", text), ("b.json", text)]).unwrap();
        let left = scratch.snapshot();
        assert_eq!(left.len(), 2, "no temporary file is left");
        assert!(left.values().all(|bytes| bytes == text.as_bytes()));
    }
}

#[test]
fn a_file_that_cannot_be_moved_into_place_leaves_those_before_it_and_no_temporary_file() {
    let scratch = Scratch::new();
    fs::create_dir_all(scratch.0.join("b.json/held")).unwrap();
    let files = [("a.json", "a"), ("b.json", "b"), ("c.json", "c")];
    assert!(replace_all(&scratch.0, &files).is_err());
    let left = fs::read_dir(&scratch.0).unwrap();
    let mut left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
    left.sort();
    assert_eq!(left, ["a.json", "b.json"]);
}

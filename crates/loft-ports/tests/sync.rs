//! A file created only where nothing is there yet.

use std::fs;

use loft_ports::sync::create_if_absent;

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

//! The manifest's format and algorithm (F-5).

use loftspec::FORMAT;
use loftspec::base::manifest::{ALGORITHM, ManifestError, check_identifiers};

#[test]
fn the_format_and_algorithm_identifiers() {
    assert_eq!(FORMAT, "loftspec/1");
    assert_eq!(ALGORITHM, "sha256-jcs/1");
    assert_eq!(check_identifiers(FORMAT, ALGORITHM), Ok(()));
}

#[test]
fn an_unknown_format_is_refused_naming_it() {
    let error = check_identifiers("loftspec/2", ALGORITHM).unwrap_err();
    assert_eq!(error, ManifestError::UnknownFormat("loftspec/2".to_owned()));
    assert!(error.to_string().contains("loftspec/2"));
}

#[test]
fn an_unknown_algorithm_is_refused_naming_it() {
    let error = check_identifiers(FORMAT, "blake3-jcs/1").unwrap_err();
    assert_eq!(
        error,
        ManifestError::UnknownAlgorithm("blake3-jcs/1".to_owned())
    );
    assert!(error.to_string().contains("blake3-jcs/1"));
}

#[test]
fn the_connected_mark_enters_no_root() {
    let plain = crate::common::small_document();
    let mut connected = plain.clone();
    connected.connected = true;
    let hashed = |document| {
        loftspec::model::hash::hash_document(document)
            .unwrap()
            .roots
    };
    assert_eq!(hashed(&connected), hashed(&plain));
}

#[test]
fn the_remote_s_address_enters_no_root() {
    let mut connected = crate::common::small_document();
    connected.connected = true;
    let mut named = connected.clone();
    named.remote = Some("https://remote.example/documents/one".to_owned());
    let hashed = |document| {
        loftspec::model::hash::hash_document(document)
            .unwrap()
            .roots
    };
    assert_eq!(hashed(&named), hashed(&connected));
}

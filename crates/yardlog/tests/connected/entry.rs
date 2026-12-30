//! An outbox entry, `yardlog-outbox/1`, read back: only a file whose record gives its version's
//! key as a UUID in lowercase, hyphenated form is an entry.

use yardlog::codec::connected::entry::{Read, read, write};

const ENDPOINT: &str = "https://yard.example.com";

/// The text of a record whose version's key is `key`, a JSON value.
fn record(key: &str) -> String {
    format!(r#"{{"record":"version","version":{{"key":{key}}}}}"#)
}

#[test]
fn a_record_whose_version_s_key_is_a_lowercase_hyphenated_uuid_reads_as_an_entry() {
    let key = "01a2a2b7-9c6e-73ee-bd66-73e76ac66b45";
    let record = record(&format!(r#""{key}""#));
    assert_eq!(
        read(write(ENDPOINT, &record).as_bytes()),
        Read::Entry {
            endpoint: ENDPOINT.to_owned(),
            key: key.to_owned(),
            record: &record,
        }
    );
}

#[test]
fn a_record_whose_version_s_key_is_anything_else_reads_as_no_entry() {
    for key in [
        r#""01A2A2B7-9C6E-73EE-BD66-73E76AC66B45""#,
        r#""01a2a2b79c6e73eebd6673e76ac66b45""#,
        r#""{01a2a2b7-9c6e-73ee-bd66-73e76ac66b45}""#,
        r#""urn:uuid:01a2a2b7-9c6e-73ee-bd66-73e76ac66b45""#,
        r#""01a2a2b7-9c6e-73ee-bd66-73e76ac66b4""#,
        r#""not a key""#,
        r#""""#,
        "7",
        "null",
    ] {
        let entry = write(ENDPOINT, &record(key));
        assert_eq!(read(entry.as_bytes()), Read::Foreign, "{key}");
    }
}

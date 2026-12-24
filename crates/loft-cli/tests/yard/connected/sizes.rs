//! What a writing command says of a version too large for a batch of its own, which stays out of
//! the outbox.

use serde_json::{Value, json};
use software_plant::yard_server::MOST_BYTES;

use crate::common::stderr;
use crate::common::yard::{Yard, document};
use crate::yard::connected::mode::{STAGE_BATCH, connected, entries, outbox, write};

#[test]
fn a_write_of_a_version_too_large_for_a_batch_names_its_block_on_standard_error_and_ends_as_offline()
 {
    let batch = json!([
        {"id": "large", "kind": "note", "stage": "build", "markdown": "x".repeat(MOST_BYTES)},
        {"id": "small", "kind": "note", "stage": "build", "markdown": "x"}
    ])
    .to_string();
    let written = |yard: &Yard, variables: &[(&'static str, String)]| {
        write(yard, STAGE_BATCH, &[]);
        write(yard, &batch, variables)
    };
    let (offline, yard) = (Yard::new(), Yard::new());
    let plain = written(&offline, &[]);
    let output = written(&yard, &connected("http://127.0.0.1:1"));
    let warning = stderr(&output);
    assert_eq!(warning.lines().count(), 1, "{warning}");
    assert!(
        warning.contains(&outbox(&yard).display().to_string()),
        "{warning}"
    );
    assert!(warning.contains("version of large "), "{warning}");
    let ids: Vec<Value> = entries(&yard)
        .iter()
        .map(|entry| entry["record"]["id"].clone())
        .collect();
    assert_eq!(ids, ["small"]);
    assert_eq!(output.status.code(), plain.status.code());
    let outcome = |output| document("write", output)["outcome"].clone();
    assert_eq!(outcome(&output), outcome(&plain));
}

//! The cleaning of what a write puts into the outbox: an account's name in a home directory's path
//! stays in Yard Log's files and goes from the entry.

use std::fs;

use serde_json::json;

use crate::common::{Tree, snapshot, write};
use crate::outbox::{connected_store, records};

#[test]
fn yard_log_s_file_keeps_the_path_as_written_and_the_entry_holds_it_cleaned() {
    let tree = Tree::new();
    let store = connected_store(&tree);
    write(
        &store,
        &json!([
            {"id": "s1", "kind": "stage", "title": "S"},
            {"id": "n1", "kind": "note", "stage": "s1", "markdown": "In /Users/nina/shelf."}
        ]),
    );
    let held = snapshot(&store.folder())
        .into_values()
        .any(|file| String::from_utf8_lossy(&file).contains("In /Users/nina/shelf."));
    assert!(held, "a file of Yard Log holds the text as written");
    let records = records(&tree.scratch, "version");
    assert_eq!(records[1]["version"]["markdown"], "In /Users/user/shelf.");
    for file in fs::read_dir(tree.scratch.0.join(".yard/outbox")).unwrap() {
        let entry = fs::read_to_string(file.unwrap().path()).unwrap();
        // Unlike `ada`, `nina` is no hexadecimal text, so no key of the entry can hold it.
        assert!(!entry.contains("nina"), "{entry}");
    }
}

//! A review of the change, a task that names no spec node at Build.

use serde_json::json;

use super::refused;
use crate::common::yard::{Yard, block};
use crate::yard::assembly::building;

#[test]
fn a_review_of_build_is_written_with_no_node_and_neither_command_makes_it_other_work() {
    let yard = building(Yard::with_spec());
    let typed = |kind: &str| {
        json!([{"id": "read", "kind": "task", "stage": "build", "title": "Read it", "type": kind}])
            .to_string()
    };
    let written = yard.write("s1", &typed("review"), &[]);
    assert_eq!(written["outcome"], "written", "{written}");
    let read = yard.read("s1", &[]);
    let review = block(&read, "read");
    assert_eq!(review["version"]["body"]["type"], "review", "{review}");
    let stale = yard.write("s1", &typed("review"), &["--based-on", "1"]);
    assert_eq!(
        stale["stale"][0]["version"]["body"]["type"], "review",
        "{stale}"
    );
    let regular = typed("regular");
    for (command, args, batch) in [
        ("write", &[][..], Some(regular.as_str())),
        ("task", &["read", "--type", "regular"], None),
    ] {
        let messages = refused(&yard, command, args, batch);
        assert!(
            messages[0].contains("block `read`, field `serves`: is required"),
            "{command}: {messages:?}"
        );
    }
}

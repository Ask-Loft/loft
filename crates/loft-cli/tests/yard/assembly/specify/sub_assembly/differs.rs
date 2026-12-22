//! A sub-assembly's `spec-change` view that does not hold its part of the main's approved spec
//! diff, or holds more: the write records it and leaves the gate spec approved unpassed, naming
//! each node that differs and how, and saying that a change of the part goes through the main's
//! Specify; a read gives the same names on the gate. An approval serving spec approved sent for a
//! sub-assembly is refused, changing no file.

use serde_json::{Value, json};

use super::{
    ADD_A_BOOK_FILE, ADDED, IN_ORDER, SERVED, TWICE, UNTITLED, added_ending, at_once, holding,
    keep_a_shelf, main_three_ways, read, share_it, sub_started, untitled_gone, viewed, write_in,
};
use crate::common::Scratch;
use crate::common::snapshot::snapshot;

/// A node of the comparison: its key, kind, name and how it differs.
fn node(key: &str, name: &str, how: &str) -> Value {
    json!({"key": key, "kind": "criterion", "name": name, "how": how})
}

/// The comparison a view of the tree of Keep a shelf, as `change` leaves it, gives with its write,
/// beside a main of three ways ([`main_three_ways`]), once the write left its gate spec approved
/// unpassed; and the sub-assembly's read then.
fn differing(change: impl FnOnce(&Scratch)) -> (Value, Value) {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    change(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let part = written["part"].clone();
    assert_eq!(part["holds"], false, "{part}");
    let says = part["says"].as_str().unwrap();
    assert!(
        says.contains("the gate spec approved stays unpassed"),
        "{says}"
    );
    assert!(
        says.contains("A change of the part goes through the main's Specify"),
        "{says}"
    );
    let given = read(&yard, &git, &sub);
    let assembly = &given["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "specify", "{assembly}");
    assert_eq!(assembly["gates"][1]["state"], "not reached", "{assembly}");
    (part, given)
}

#[test]
fn a_node_of_the_part_the_view_lacks_or_holds_where_the_spec_diff_removes_it_is_named() {
    let (part, _) = differing(at_once);
    let untitled = "A book added without a title is refused with an error naming the title.";
    assert_eq!(
        part["differs"],
        json!([
            node(UNTITLED, untitled, "unremoved"),
            node(TWICE, "A book added twice appears once.", "lacking"),
        ])
    );
}

#[test]
fn a_node_standing_otherwise_than_the_main_s_approved_spec_diff_has_it_is_named() {
    let (part, _) = differing(|sub| {
        added_ending(sub, "appears on the shelf at last.");
        untitled_gone(sub, true);
    });
    let at_last = "A book added with a title and an author appears on the shelf at last.";
    assert_eq!(part["differs"], json!([node(ADDED, at_last, "otherwise")]));
}

/// The criterion [`IN_ORDER`] as a view outside the part changes it.
const NEWEST: &str = "Books list in the order they were added, the newest last.";

#[test]
fn a_node_outside_the_part_that_the_view_changes_is_named_and_a_read_gives_it_on_the_gate() {
    let (part, given) = differing(|sub| {
        keep_a_shelf(sub);
        share_it(sub);
        sub.edit(
            ADD_A_BOOK_FILE,
            "name: \"Books list in the order they were added.\"",
            &format!("name: \"{NEWEST}\""),
        );
    });
    let shared = "An edit made through the link is refused, and the link says so.";
    assert_eq!(
        part["differs"],
        json!([
            node(IN_ORDER, NEWEST, "outside"),
            node(SERVED, shared, "outside"),
        ])
    );
    let gate = &given["yardLog"]["assembly"]["gates"][1];
    assert_eq!(gate["id"], "spec-approved");
    assert_eq!(gate["part"], part, "{gate}");
}

#[test]
fn a_node_outside_the_part_is_named_whatever_base_the_view_names() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    keep_a_shelf(&sub);
    share_it(&sub);
    // The commit checked out holds the tree as it is, the node outside the part with it, and the
    // view names it as its base.
    let git = holding(git, ("HEAD", &sub), 0x5000);
    let view = json!([{"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change",
                       "base": "HEAD"}]);
    let (code, written) = write_in(&yard, &git, &sub, &view, &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"]["holds"], false, "{written}");
}

#[test]
fn an_approval_serving_spec_approved_sent_for_a_sub_assembly_is_refused_changing_no_file() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    keep_a_shelf(&sub);
    let before = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    let batch = json!([
        {"id": "view", "kind": "loft", "stage": "specify", "view": "spec-change"},
        {"id": "spec", "kind": "approval", "stage": "specify", "title": "Mine",
         "markdown": "My own.", "gate": "spec-approved"}
    ]);
    let (code, refused) = write_in(&yard, &git, &sub, &batch, &["--send"]);
    assert_eq!(code, Some(1), "{refused}");
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let messages: Vec<&str> = (refused["errors"].as_array().unwrap().iter())
        .filter_map(|error| error["message"].as_str())
        .collect();
    assert!(
        (messages.iter())
            .any(|message| message.contains("the main accepts the sub-assembly's part")),
        "{messages:?}"
    );
    let after = (snapshot(&yard.scratch.0), snapshot(&sub.0));
    assert!(after == before, "a file changed");
}

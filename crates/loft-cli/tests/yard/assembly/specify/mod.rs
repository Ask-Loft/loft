//! Specify through the commands and the hooks: `spec/` changes at Specify alone, whatever level
//! the guards act at; the approval serving spec approved follows a `spec-change` view of the
//! tree's state root; and the read gives the spec diff it pins, with its counts, its measure, its
//! blast radius and the commit of the branch that holds its state root.

mod answer;
mod flag;
mod measure;
mod parts;
mod pinned;
mod sub_assembly;

use serde_json::{Value, json};

use super::{answering, approve, assembly, moving, specified, specifying, started_with};
use crate::common::served::Served;
use crate::common::snapshot::snapshot;
use crate::common::yard::claude::{PRODUCT, denied, guards, hook, input};
use crate::common::yard::{Yard, block};

/// A criterion of the Reading List, in the Feature Share a list.
pub const SHARE: &str = "products/reading-list/sharing/share-a-list.yaml";
/// The accepted decision Store a shelf in one file.
pub const STORE_A_SHELF: &str = "decisions/store-a-shelf-in-one-file.yaml";
pub const STORE_A_SHELF_KEY: &str = "00000000-0000-4000-8000-000000000064";

/// A `PreToolUse` of session `s1`'s main agent that edits `path`, from the tree's top.
fn editing(yard: &Yard, path: &str) -> Value {
    let mut start = input(yard, "PreToolUse", "s1");
    start["tool_name"] = json!("Edit");
    start["tool_input"] = json!({"file_path": yard.scratch.0.join(path).display().to_string()});
    start
}

fn served(yard: &Yard) -> Served {
    Served::start(yard, &["--tree", &yard.scratch.0.display().to_string()])
}

#[test]
fn an_edit_under_spec_at_order_is_denied_naming_the_station_even_where_the_guards_only_record() {
    let mut yard = started_with(Yard::with_spec());
    yard.git = yard.git.clone().with_config("loft.guards", "record");
    let _served = served(&yard);
    let document = hook(&yard, &editing(&yard, PRODUCT), None);
    let reason = denied(&document).expect("the edit is denied");
    assert!(reason.contains("`spec-outside-specify`"), "{reason}");
    assert!(reason.contains("at `order`"), "{reason}");
    assert!(reason.contains("sent back to Specify"), "{reason}");
    assert_eq!(
        guards(&yard),
        [("spec-outside-specify".to_owned(), "refused".to_owned())]
    );
}

#[test]
fn an_edit_under_spec_at_specify_is_let_through_and_one_at_build_is_denied() {
    let yard = specifying(Yard::with_spec());
    let _served = served(&yard);
    let document = hook(&yard, &editing(&yard, PRODUCT), None);
    assert_eq!(denied(&document), None, "{document}");
    yard.write("s1", &specified("view", "spec"), &["--send"]);
    approve(&yard, "spec");
    let document = hook(&yard, &editing(&yard, PRODUCT), None);
    let reason = denied(&document).expect("the edit is denied at Build");
    assert!(reason.contains("at `build`"), "{reason}");
}

#[test]
fn an_approval_serving_spec_approved_with_no_view_of_the_state_root_is_refused_naming_the_view() {
    let yard = specifying(Yard::with_spec());
    let before = snapshot(&yard.scratch.0);
    let alone = json!([answering("spec")]);
    let refused = yard.write("s1", &alone.to_string(), &["--send"]);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let message = refused["errors"][0]["message"].as_str().unwrap();
    assert!(message.contains("`spec-change` view"), "{message}");
    assert!(snapshot(&yard.scratch.0) == before, "a file changed");
}

#[test]
fn the_approved_view_is_pinned_and_build_reads_it_as_the_spec_diff_a_change_of_nothing_included() {
    let yard = specifying(Yard::with_spec());
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let waiting = assembly(&yard);
    assert_eq!(waiting["specDiff"]["pinned"], false, "{waiting}");
    approve(&yard, "spec");
    yard.write("s1", &moving("specify", "build"), &[]);
    let read = yard.read("s1", &[]);
    let built = &read["yardLog"]["assembly"];
    assert_eq!(built["station"], "build");
    let view = &block(&read, "view")["key"];
    assert_eq!(&built["pins"][0]["view"], view);
    let diff = &built["specDiff"];
    assert_eq!(&diff["view"], view);
    assert_eq!(diff["pinned"], true);
    assert_eq!(diff["unchanged"], true);
    assert_eq!(diff["stateRoot"], built["pins"][0]["stateRoot"]);
    assert_eq!(diff["counts"], json!([]));
}

#[test]
fn the_spec_diff_gives_its_counts_and_its_blast_radius_apart_from_what_it_adds() {
    let yard = specifying(Yard::with_spec());
    yard.scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
    yard.scratch
        .edit(STORE_A_SHELF, "  kind: accepted\n", "  kind: retired\n");
    yard.scratch.edit(
        STORE_A_SHELF,
        "  outcome: \"One JSON file per shelf.\"\n",
        "  outcome: \"One JSON file per shelf.\"\n  rationale: \"Shelves move to a database.\"\n",
    );
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    let diff = &assembly(&yard)["specDiff"];
    assert_eq!(diff["unchanged"], false);
    let counted = |kind: &str| {
        diff["counts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|count| count["kind"] == kind)
            .cloned()
    };
    assert_eq!(
        counted("criterion"),
        Some(json!({"kind": "criterion", "added": 0, "changed": 1, "removed": 0}))
    );
    assert_eq!(counted("decision").unwrap()["changed"], 1);
    let radius = &diff["blastRadius"];
    let changed: Vec<&str> = radius["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node["kind"].as_str().unwrap())
        .collect();
    assert_eq!(changed, ["criterion", "decision"]);
    assert_eq!(radius["retired"][0]["key"], STORE_A_SHELF_KEY, "{radius}");
    assert_eq!(radius["retired"][0]["kind"], "decision");
    assert_eq!(radius["superseded"], json!([]));
    assert_eq!(radius["removed"], json!([]));
}

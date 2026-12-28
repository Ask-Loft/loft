//! A sub-assembly's part of its main's approved spec diff, accepted in the main: its brief at
//! Specify names the part's nodes, the state root the main pinned and the commit of the main's
//! branch that holds it; a `spec-change` view of its tree that holds the part and nothing else
//! passes its gate spec approved by the person's approval of the main's spec diff, naming it and
//! the person, and pins the view by its state root as an approved spec diff is pinned. A Feature
//! Group's list of its Features and a Product's list of its Feature Groups count only those of the
//! part, and a node of the part the base already holds is left out.

use std::fs;

use serde_json::{Value, json};

use super::{
    ADD_A_BOOK_FILE, ADDED, MAIN, PINNED, SERVED, SUB_HEAD, TWICE, at_once, committing_spec,
    document, holding, keep_a_shelf, main_planned, main_three_ways, main_with, path, pinned_root,
    read, run, share_it, sub_started, untitled_gone, viewed, write_in,
};
use crate::common::Scratch;
use crate::common::base::COMMIT;
use crate::common::yard::{Yard, block};

/// A main whose approved spec diff gives Keep a shelf the criterion [`ADDED`] changed, and a
/// sub-assembly of it at Specify whose view holds that part and nothing else: the main, the
/// sub-assembly's read, and its write's result.
fn accepted() -> (Yard, Value, Value) {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    at_once(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let given = read(&yard, &git, &sub);
    (yard, given, written)
}

#[test]
fn a_view_holding_the_part_and_nothing_else_passes_spec_approved_by_the_main_s_approval() {
    let (yard, given, written) = accepted();
    assert_eq!(written["part"], json!({"holds": true}));
    let main = yard.read("s1", &[]);
    let assembly = &given["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "build", "{assembly}");
    let gate = &assembly["gates"][1];
    assert_eq!(
        (&gate["id"], &gate["state"]),
        (&json!("spec-approved"), &json!("passed"))
    );
    let passed = &gate["passed"];
    assert_eq!(passed["block"], block(&main, "spec")["key"]);
    assert_eq!(passed["main"], main["yardLog"]["key"]);
    assert_eq!(
        passed["act"]["by"],
        json!({"name": "Ada Reader", "email": "ada@example.com"})
    );
    assert_eq!(passed["channel"], "terminal");
    assert_eq!(gate.get("part"), None, "{gate}");
    let specify = &assembly["cycles"][1];
    assert_eq!(specify["station"], "specify");
    assert_eq!(specify["end"]["how"], "accepted");
    assert_eq!(specify["end"]["main"], main["yardLog"]["key"]);
    assert_eq!(specify["end"]["block"], block(&main, "spec")["key"]);
    assert_eq!(assembly["cycles"][2]["station"], "build");
    assert_eq!(
        given["submissions"],
        json!([]),
        "nothing is put to the person"
    );
}

/// The commit of the sub-assembly's branch that committed its `spec/` once its view held its part.
const SUB_PINNED: &str = "5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b5b";

#[test]
fn the_sub_assembly_s_spec_diff_is_pinned_by_the_state_root_of_its_view_and_leads_to_the_commit_that_holds_it()
 {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    at_once(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    let given = read(&yard, &git, &sub);
    let assembly = &given["yardLog"]["assembly"];
    let view = &block(&given, "view")["key"];
    let pin = &assembly["pins"][0];
    assert_eq!(&pin["view"], view, "{assembly}");
    assert!(pin["stateRoot"].is_string(), "{pin}");
    assert_eq!(pin.get("commit"), None, "no commit holds it yet: {pin}");
    let diff = &assembly["specDiff"];
    assert_eq!(&diff["view"], view);
    assert_eq!(diff["pinned"], true);
    assert_eq!(diff["stateRoot"], pin["stateRoot"]);
    assert_eq!(
        (diff.get("commit"), &diff["committed"]),
        (None, &json!(false))
    );
    assert_eq!(
        diff["counts"],
        json!([{"kind": "criterion", "added": 0, "changed": 1, "removed": 0}])
    );
    // The sub-assembly commits its `spec/`: the next read leads to that commit, and to no other.
    let git = committing_spec(git, COMMIT, &[PINNED, SUB_PINNED]).base("sub-pinned", SUB_PINNED);
    let git = holding(git, ("sub-pinned", &sub), 0x5000);
    let assembly = &read(&yard, &git, &sub)["yardLog"]["assembly"];
    assert_eq!(assembly["pins"][0]["commit"], SUB_PINNED, "{assembly}");
    let diff = &assembly["specDiff"];
    assert_eq!(
        (&diff["commit"], diff.get("committed")),
        (&json!(SUB_PINNED), None)
    );
    assert_ne!(diff["commit"], SUB_HEAD);
}

/// The Feature Group Lending, the Features Lend a book and Borrow a book of it, the Feature Group
/// Gifts and its Feature Give a list, each with a Requirement and a criterion.
const LENDING: &str = "00000000-0000-4000-8000-0000000000a0";
const LEND: &str = "00000000-0000-4000-8000-0000000000a1";
const BORROW: &str = "00000000-0000-4000-8000-0000000000a4";
const GIFTS: &str = "00000000-0000-4000-8000-0000000000a7";
const GIVE: &str = "00000000-0000-4000-8000-0000000000a8";

/// The key of the node numbered `at`, past those the Reading List holds.
fn key(at: u8) -> String {
    format!("00000000-0000-4000-8000-0000000000{at:02x}")
}

/// Writes the Feature numbered `at` of the Feature Group `group`, by its slug and its name, whose
/// one Requirement and criterion take the next two numbers.
fn feature(scratch: &Scratch, (group, at): (&str, u8), (slug, name): (&str, &str)) {
    let text = format!(
        "key: {}\nslug: {slug}\nname: \"{name}\"\nrequirements:\n  - key: {}\n    statement:\n      \
         form: event_driven\n      when: \"a reader asks for it\"\n      system: \"the shelf\"\n      \
         shall: \"do as the reader asks.\"\n    criteria:\n      - key: {}\n        name: \"{name} \
         does as the reader asks.\"\n",
        key(at),
        key(at + 1),
        key(at + 2)
    );
    let file = scratch.file(&format!("products/reading-list/{group}/{slug}.yaml"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// Adds the Feature Group Lending with Lend a book and, where `whole` says, Borrow a book, and,
/// where `whole` says, the Feature Group Gifts with Give a list.
fn lending(scratch: &Scratch, whole: bool) {
    feature(scratch, ("lending", 0xa1), ("lend-a-book", "Lend a book"));
    let (borrow, gifts) = if whole {
        feature(
            scratch,
            ("lending", 0xa4),
            ("borrow-a-book", "Borrow a book"),
        );
        feature(scratch, ("gifts", 0xa8), ("give-a-list", "Give a list"));
        let gifts = format!(
            "  - key: {GIFTS}\n    slug: gifts\n    name: \"Gifts\"\n    features:\n      - {GIVE}\n"
        );
        (format!("      - {BORROW}\n"), gifts)
    } else {
        (String::new(), String::new())
    };
    let lending = format!(
        "  - key: {LENDING}\n    slug: lending\n    name: \"Lending\"\n    features:\n      - \
         {LEND}\n{borrow}{gifts}"
    );
    scratch.append("products/reading-list/product.yaml", &lending);
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_feature_group_s_features_and_a_product_s_feature_groups_count_only_those_of_the_part() {
    let yard = main_with(
        |scratch| lending(scratch, true),
        (&[LEND], &[BORROW, GIVE]),
        (&[LEND], &[BORROW, GIVE]),
    );
    let main = yard.read("s1", &[]);
    let parts = &main["yardLog"]["assembly"]["parts"];
    let keys: Vec<&Value> = (parts[0]["nodes"].as_array().unwrap().iter())
        .map(|node| &node["key"])
        .collect();
    assert!(keys.contains(&&json!(LENDING)), "{parts}");
    assert!(!keys.contains(&&json!(GIFTS)), "{parts}");
    let (sub, git) = sub_started(&yard, |_| {});
    lending(&sub, false);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}));
    let given = read(&yard, &git, &sub);
    assert_eq!(given["yardLog"]["assembly"]["station"], "build");
}

#[test]
fn a_node_of_the_part_the_base_already_holds_as_approved_is_left_out_of_the_comparison() {
    let yard = main_three_ways();
    // Another sub-assembly shipped the change and the removal before this one started.
    let shipped = |scratch: &Scratch| {
        at_once(scratch);
        untitled_gone(scratch, false);
    };
    let (sub, git) = sub_started(&yard, shipped);
    let added = "appears on the shelf at once.\"\n";
    let twice = format!(
        "{added}      - key: {TWICE}\n        name: \"A book added twice appears once.\"\n"
    );
    sub.edit(ADD_A_BOOK_FILE, added, &twice);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}));
    let assembly = &read(&yard, &git, &sub)["yardLog"]["assembly"];
    assert_eq!(assembly["station"], "build", "{assembly}");
    assert_eq!(
        assembly["specDiff"]["counts"],
        json!([{"kind": "criterion", "added": 1, "changed": 0, "removed": 0}])
    );
}

/// The tip of `origin/develop` once Share it merged into it.
const FETCHED_TIP: &str = "4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f";

#[test]
fn a_sibling_s_part_the_base_holds_as_git_last_fetched_it_is_not_named_while_the_local_base_lags() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    // Share it merged into `origin/develop`, which `develop` tracks; the sub-assembly fetched it
    // and rebased onto it, so its tree holds Share it's part, while `develop` lags behind.
    let fetched = Scratch::with_reading_list();
    share_it(&fetched);
    let git = (git.with_config("remote.origin.url", "https://forge.example/shelf.git"))
        .tracking("develop", "origin/develop")
        .base("refs/remotes/origin/develop", FETCHED_TIP)
        .base("origin/develop", FETCHED_TIP);
    let git = holding(git, ("refs/remotes/origin/develop", &fetched), 0x3000);
    let git = holding(git, ("origin/develop", &fetched), 0x3800);
    // The simulator answers the main's worktree as it answers the sub-assembly's.
    let git = committing_spec(git, FETCHED_TIP, &[PINNED]);
    keep_a_shelf(&sub);
    share_it(&sub);
    let (code, written) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{written}");
    assert_eq!(written["part"], json!({"holds": true}), "{written}");
}

#[test]
fn the_brief_at_specify_names_each_node_of_the_part_the_state_root_the_main_pinned_and_the_commit_that_holds_it()
 {
    let yard = main_planned();
    let (sub, git) = sub_started(&yard, |_| {});
    let tree = path(&sub);
    let output = run(
        &yard,
        &git,
        &["assembly", "brief", "--session", "s1", "--tree", &tree],
    );
    let briefed = document("assembly-brief", &output);
    assert_eq!(briefed["station"]["id"], "specify", "{briefed}");
    let text = briefed["text"].as_str().unwrap();
    let node = format!(
        "- changed criterion `{ADDED}`: A book added with a title and an author appears on the \
         shelf at once."
    );
    assert!(text.contains(&node), "{text}");
    let root = pinned_root(&yard);
    let pinned = format!(
        "pinned at the state root `{root}`, which the commit `{PINNED}` of the main's branch \
         `{MAIN}` holds."
    );
    assert!(text.contains(&pinned), "{text}");
    assert!(text.contains("A reader keeps a shelf."), "{text}");
    assert!(!text.contains("A reader shares it."), "{text}");
    assert!(!text.contains(SERVED), "{text}");
}

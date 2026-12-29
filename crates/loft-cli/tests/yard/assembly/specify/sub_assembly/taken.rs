//! `loft yard assembly part`: a sub-assembly at Specify writes its part of the main's approved spec
//! diff onto its tree, each node as that spec diff has it and every other as the base holds it, so
//! that a `spec-change` view of the tree holds the part and nothing else; run again, it changes no
//! file, and it writes nothing to Yard Log. A branch whose Yard Log is no sub-assembly's, a
//! sub-assembly past Specify, a main no worktree holds, one sent back since its approval, one
//! whose branch holds its approved state in no commit and a part whose label the base gives
//! another node are refused, changing no file.

use std::fs;

use serde_json::{Value, json};
use software_plant::GitScenario;

use super::accepted::{BORROW, GIFTS, GIVE, LEND, LENDING, lending};
use super::{
    ADD_A_BOOK, ADD_A_BOOK_FILE, ADDED, IN_ORDER, MAIN, SERVED, SHARE, SHARE_A_LIST, SUB, TWICE,
    UNTITLED, at_once, committing_spec, main_three_ways, main_with, path, pinned_root, read, run,
    seen_from, share_it, start, sub_brief, sub_git, sub_started, untitled_gone, viewed, write_in,
};
use crate::common::Scratch;
use crate::common::base::COMMIT;
use crate::common::snapshot::snapshot;
use crate::common::yard::{Yard, document};

/// `loft yard assembly part` by session `s1` for the worktree `tree`, with git answering from
/// `git`: its exit status and document.
fn part(yard: &Yard, git: &GitScenario, tree: &Scratch) -> (Option<i32>, Value) {
    let tree = path(tree);
    let output = run(
        yard,
        git,
        &["assembly", "part", "--session", "s1", "--tree", &tree],
    );
    (output.status.code(), document("assembly-part", &output))
}

/// The key and kind of each node a list of the result names.
fn named(taken: &Value, list: &str) -> Vec<(String, String)> {
    let nodes = taken[list].as_array().unwrap().iter();
    let mut named: Vec<(String, String)> = nodes
        .map(|node| {
            (
                node["key"].as_str().unwrap().to_owned(),
                node["kind"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    named.sort();
    named
}

fn criteria(keys: &[&str]) -> Vec<(String, String)> {
    let mut named: Vec<(String, String)> = (keys.iter())
        .map(|key| ((*key).to_owned(), "criterion".to_owned()))
        .collect();
    named.sort();
    named
}

#[test]
fn the_part_is_written_onto_the_tree_so_that_a_view_of_it_holds_the_part_and_nothing_else() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let revision = read(&yard, &git, &sub)["revision"].clone();
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    assert_eq!(taken["outcome"], "written", "{taken}");
    assert_eq!(
        named(&taken, "written"),
        criteria(&[ADDED, TWICE]),
        "{taken}"
    );
    assert_eq!(named(&taken, "removed"), criteria(&[UNTITLED]), "{taken}");
    let twice = (taken["written"].as_array().unwrap().iter())
        .find(|node| node["key"] == TWICE)
        .unwrap();
    assert_eq!(twice["name"], "A book added twice appears once.");
    assert_eq!(
        taken["removed"][0]["name"],
        "A book added without a title is refused with an error naming the title."
    );
    assert_eq!(taken["stateRoot"], pinned_root(&yard));
    let added = fs::read_to_string(sub.file(ADD_A_BOOK_FILE)).unwrap();
    assert!(added.contains("appears on the shelf at once."), "{added}");
    assert!(
        added.contains(TWICE) && !added.contains(UNTITLED),
        "{added}"
    );
    // Share it's part stays as the base holds it.
    let base = Scratch::with_reading_list();
    let share = |scratch: &Scratch| fs::read_to_string(scratch.file(SHARE)).unwrap();
    assert_eq!(share(&sub), share(&base));
    assert_eq!(
        read(&yard, &git, &sub)["revision"],
        revision,
        "Yard Log is left as it is"
    );
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

#[test]
fn run_again_on_a_tree_that_holds_the_part_the_command_changes_no_file() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(
        (code, &taken["outcome"]),
        (Some(0), &json!("written")),
        "{taken}"
    );
    let before = snapshot(&sub.0);
    let (code, again) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{again}");
    assert_eq!(again["outcome"], "unchanged", "{again}");
    assert_eq!(
        (&again["written"], &again["removed"]),
        (&json!([]), &json!([]))
    );
    assert!(snapshot(&sub.0) == before, "a file changed");
}

#[test]
fn every_node_outside_the_part_is_put_back_as_the_base_holds_it() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    // An earlier part, or an edit by hand, changed Share it's criterion and half of the part.
    share_it(&sub);
    at_once(&sub);
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    assert_eq!(
        named(&taken, "written"),
        criteria(&[SERVED, TWICE]),
        "{taken}"
    );
    let base = Scratch::with_reading_list();
    let share = |scratch: &Scratch| fs::read_to_string(scratch.file(SHARE)).unwrap();
    assert_eq!(share(&sub), share(&base));
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

#[test]
fn a_feature_group_and_a_product_gain_only_the_features_and_feature_groups_of_the_part() {
    let yard = main_with(
        |scratch| lending(scratch, true),
        (&[LEND], &[BORROW, GIVE]),
        (&[LEND], &[BORROW, GIVE]),
    );
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let written: Vec<&str> = (taken["written"].as_array().unwrap().iter())
        .map(|node| node["key"].as_str().unwrap())
        .collect();
    assert!(
        written.contains(&LENDING) && written.contains(&LEND),
        "{taken}"
    );
    assert!(
        !written.contains(&BORROW) && !written.contains(&GIFTS),
        "{taken}"
    );
    let product = fs::read_to_string(sub.file("products/reading-list/product.yaml")).unwrap();
    assert!(product.contains(LEND), "{product}");
    assert!(
        !product.contains(BORROW) && !product.contains(GIFTS),
        "{product}"
    );
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

#[test]
fn a_node_of_the_part_the_base_already_holds_as_approved_is_left_as_the_base_holds_it() {
    let yard = main_three_ways();
    // Another sub-assembly shipped the change and the removal before this one started.
    let shipped = |scratch: &Scratch| {
        at_once(scratch);
        untitled_gone(scratch, false);
    };
    let (sub, git) = sub_started(&yard, shipped);
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    assert_eq!(named(&taken, "written"), criteria(&[TWICE]), "{taken}");
    assert_eq!(named(&taken, "removed"), [], "{taken}");
}

/// The Component Catalog that a spec diff adds, its Constraint and the file that holds both.
const CATALOG: &str = "00000000-0000-4000-8000-0000000000c0";
const SMALL: &str = "00000000-0000-4000-8000-0000000000c1";
const CATALOG_FILE: &str = "components/catalog.yaml";

/// Adds Catalog, whose Constraint holds at most `books`, realized by Add a book and, where `shared`
/// says, by Share a list.
fn catalog(scratch: &Scratch, books: &str, shared: bool) {
    let text = format!(
        "key: {CATALOG}\nslug: catalog\nname: \"Catalog\"\nconstraints:\n  - key: {SMALL}\n    \
         name: \"The catalog shall hold at most {books} books.\"\n"
    );
    fs::write(scratch.file(CATALOG_FILE), text).unwrap();
    let realizing = |file: &str, realized: &str| {
        let from = format!("realizes:\n  - {realized}\n");
        scratch.edit(file, &from, &format!("{from}  - {CATALOG}\n"));
    };
    realizing(ADD_A_BOOK_FILE, "00000000-0000-4000-8000-00000000003c");
    if shared {
        realizing(SHARE, "00000000-0000-4000-8000-000000000041");
    }
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_later_part_takes_a_component_the_base_already_holds_as_the_base_holds_it() {
    // Keep a shelf brings Catalog with its Constraint; Share it holds Catalog for Share a list.
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", true);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST, CATALOG]),
    );
    // Keep a shelf merged, and the base revised the Constraint since.
    let (based, sub) = (Scratch::with_reading_list(), Scratch::with_reading_list());
    for scratch in [&based, &sub] {
        at_once(scratch);
        catalog(scratch, "two thousand", false);
    }
    let git = sub_git(&yard, &sub, &based);
    let (code, started) = start(&yard, &git, (&sub, "share"), &[]);
    assert_eq!(code, Some(0), "{started}");
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let mut written = vec![
        (SHARE_A_LIST.to_owned(), "feature".to_owned()),
        (SERVED.to_owned(), "criterion".to_owned()),
    ];
    written.sort();
    assert_eq!(named(&taken, "written"), written, "{taken}");
    let file = |scratch: &Scratch| fs::read_to_string(scratch.file(CATALOG_FILE)).unwrap();
    assert_eq!(file(&sub), file(&based));
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

/// Gives Catalog [`SMALL`] as a Quality Attribute in place of its Constraint, under the same key.
fn small_as_a_quality(scratch: &Scratch) {
    let text = format!(
        "key: {CATALOG}\nslug: catalog\nname: \"Catalog\"\nqualityAttributes:\n  - key: {SMALL}\n    \
         name: \"The catalog shall answer a search within 2 seconds at the 95th percentile.\"\n    \
         qaKind: latency\n    qualityTarget:\n      metric: \"catalog.search.wall-time\"\n      \
         band:\n        kind: at_most\n        upper: \"2\"\n      unit: \"s\"\n      \
         aggregation: p95\n      scenario: \"a search of a thousand books\"\n      \
         environment: \"the reference machine\"\n"
    );
    fs::write(scratch.file(CATALOG_FILE), text).unwrap();
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_node_of_the_part_whose_kind_the_spec_diff_changed_is_written_in_its_new_kind() {
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", false);
        small_as_a_quality(scratch);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SERVED]),
    );
    // The base holds Catalog with its Constraint, which the main's spec diff makes a Quality
    // Attribute under the same key.
    let (sub, git) = sub_started(&yard, |scratch| catalog(scratch, "a thousand", false));
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let written = fs::read_to_string(sub.file(CATALOG_FILE)).unwrap();
    assert!(written.contains("qualityAttributes:"), "{written}");
    assert!(!written.contains("constraints:"), "{written}");
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

/// Binds Catalog's Constraint [`SMALL`] to the category `storage.size`, which the registry gains.
fn small_bound(scratch: &Scratch) {
    let named = "at most a thousand books.\"\n";
    let binding =
        "    constraintBinding:\n      category: storage.size\n      requiredValue: \"1000\"\n";
    scratch.edit(CATALOG_FILE, named, &format!("{named}{binding}"));
    let mut registry = fs::read_to_string(scratch.file("categories.yaml")).unwrap();
    registry.push_str(
        "- key: 00000000-0000-4000-8000-0000000000c2\n  name: storage.size\n  \
         definition: \"How many books a store holds.\"\n",
    );
    fs::write(scratch.file("categories.yaml"), registry).unwrap();
    let formatted = scratch.loft(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
}

#[test]
fn a_category_a_node_of_the_part_is_bound_to_joins_the_tree_s_registry() {
    let change = |scratch: &Scratch| {
        at_once(scratch);
        share_it(scratch);
        catalog(scratch, "a thousand", false);
        small_bound(scratch);
    };
    let yard = main_with(
        change,
        (&[ADD_A_BOOK, CATALOG], &[SHARE_A_LIST]),
        (&[ADD_A_BOOK, CATALOG], &[SERVED]),
    );
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, taken) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0), "{taken}");
    let registry = fs::read_to_string(sub.file("categories.yaml")).unwrap();
    assert!(registry.contains("name: storage.size"), "{registry}");
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    assert_eq!(viewed["part"], json!({"holds": true}), "{viewed}");
}

#[test]
fn the_brief_at_specify_says_to_write_the_part_with_the_command_and_then_record_the_view() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let briefed = sub_brief(&yard, &git, &sub);
    let text = briefed["text"].as_str().unwrap();
    let write = text.find("Write it onto the tree with `loft yard assembly part`");
    let view = text.find("then record a `spec-change` view");
    assert!(write.is_some() && view.is_some(), "{text}");
    assert!(write < view, "{text}");
}

/// Asserts that `loft yard assembly part` for the worktree `tree` is refused, saying each of
/// `words`, and changes no file of it.
fn refused(yard: &Yard, git: &GitScenario, tree: &Scratch, words: &[&str]) {
    let before = snapshot(&tree.0);
    let (code, taken) = part(yard, git, tree);
    assert_eq!(code, Some(1), "{taken}");
    assert_eq!(taken["outcome"], "refused", "{taken}");
    let message = taken["errors"][0]["message"].as_str().unwrap();
    for said in words {
        assert!(message.contains(said), "{said}: {message}");
    }
    assert!(snapshot(&tree.0) == before, "a file changed");
}

#[test]
fn a_branch_whose_yard_log_is_no_sub_assembly_s_is_refused() {
    let yard = main_three_ways();
    let only = "only a sub-assembly takes a part";
    let main = seen_from(&yard, (&yard.scratch, MAIN), false, &[]);
    refused(&yard, &main, &yard.scratch, &[only, "a main one"]);
    let none = Scratch::with_reading_list();
    let git = seen_from(&yard, (&none, "feat/none"), false, &[]);
    refused(&yard, &git, &none, &[only, "no Yard Log"]);
    let plain = Scratch::with_reading_list();
    let git = seen_from(&yard, (&plain, "feat/plain"), false, &[]);
    let stage = json!([{"id": "work", "kind": "stage", "title": "Work", "status": "active"}]);
    let (code, opened) = write_in(&yard, &git, &plain, &stage, &[]);
    assert_eq!(code, Some(0), "{opened}");
    refused(&yard, &git, &plain, &[only, "a plain one"]);
}

#[test]
fn a_sub_assembly_past_specify_is_refused_naming_its_station() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let (code, _) = part(&yard, &git, &sub);
    assert_eq!(code, Some(0));
    let (code, viewed) = write_in(&yard, &git, &sub, &viewed("view"), &[]);
    assert_eq!(code, Some(0), "{viewed}");
    refused(
        &yard,
        &git,
        &sub,
        &["stands at `build`", "at Specify alone"],
    );
}

#[test]
fn a_main_no_worktree_holds_is_refused_naming_it() {
    let yard = main_three_ways();
    let (sub, _) = sub_started(&yard, |_| {});
    let key = yard.read("s1", &[])["yardLog"]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let unlisted = seen_from(&yard, (&sub, SUB), false, &[]);
    refused(
        &yard,
        &unlisted,
        &sub,
        &["no worktree holds the main Assembly's Yard Log", &key],
    );
}

#[test]
fn a_main_sent_back_since_its_approval_is_refused_saying_the_part_waits_on_the_person() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let main = seen_from(&yard, (&yard.scratch, MAIN), false, &[(&sub, SUB)]);
    let args = [
        "yard",
        "assembly",
        "back",
        "--session",
        "s1",
        "--to",
        "specify",
        "--reason",
        "Wait.",
    ];
    let sent = yard
        .scratch
        .command(Some(&main), &yard.clock)
        .args(args)
        .output()
        .unwrap();
    assert!(sent.status.success(), "{sent:?}");
    refused(
        &yard,
        &git,
        &sub,
        &["waits on the person's approval in the main", MAIN],
    );
}

#[test]
fn a_main_whose_branch_holds_its_approved_state_in_no_commit_is_refused_naming_both() {
    let yard = main_three_ways();
    let (sub, git) = sub_started(&yard, |_| {});
    let uncommitted = committing_spec(git, COMMIT, &[]);
    let root = pinned_root(&yard);
    refused(&yard, &uncommitted, &sub, &[&format!("`{MAIN}`"), &root]);
}

/// The label `spec/labels.yaml` under `scratch` gives `key`.
fn label_of(scratch: &Scratch, key: &str) -> String {
    let text = fs::read_to_string(scratch.file("labels.yaml")).unwrap();
    let at = text.find(&format!("- key: {key}\n")).unwrap();
    let line = text[at..].lines().nth(1).unwrap();
    line.trim().strip_prefix("label: ").unwrap().to_owned()
}

/// Gives [`ADDED`] the label of [`IN_ORDER`], and [`IN_ORDER`] that of [`ADDED`].
fn labels_traded(scratch: &Scratch) {
    let (added, in_order) = (label_of(scratch, ADDED), label_of(scratch, IN_ORDER));
    let labeled = |key: &str, label: &str| format!("{key}\n    label: {label}\n");
    let file = scratch.file("labels.yaml");
    let text = (fs::read_to_string(&file).unwrap())
        .replace(&labeled(ADDED, &added), &labeled(ADDED, &in_order))
        .replace(&labeled(IN_ORDER, &in_order), &labeled(IN_ORDER, &added));
    fs::write(&file, text).unwrap();
}

#[test]
fn a_part_whose_label_the_base_gives_another_node_is_refused_naming_both() {
    let yard = main_three_ways();
    let added = label_of(&yard.scratch, ADDED);
    let (sub, git) = sub_started(&yard, labels_traded);
    let label = format!("the label {added},");
    refused(&yard, &git, &sub, &[ADDED, &label, IN_ORDER]);
}

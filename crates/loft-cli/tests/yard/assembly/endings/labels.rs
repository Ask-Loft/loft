//! `loft publish` on the publish branch labeling the shipped Assemblies its `.yard/` holds: each
//! one neither dropped nor labeled takes the next `A-<n>`, in the order it reached the branch, in
//! a labels file of its own beside its root, which binds each node of its approved spec diff to
//! the label that node holds after the publish. The Assemblies are built on their own branches,
//! then their folders are brought into one tree on `main`, as merges bring them.

use std::fs;
use std::path::Path;
use std::process::Output;

use loftspec::change::publish::ReadTree;
use loftspec::identity::Key;
use loftspec_store::FileStore;
use serde_json::Value;
use software_plant::{Clock, GitScenario};
use yardlog::assembly::labels::Labels;
use yardlog::codec::labels::read_labels;

use super::{approved_to_ship, dropped, pr};
use crate::common::snapshot::snapshot;
use crate::common::yard::Yard;
use crate::common::{EPOCH, stderr, stdout};
use crate::yard::assembly::specify::SHARE;
use crate::yard::assembly::{approve, assembly, specified, specifying, started_with};

/// A day, in seconds.
const DAY: u64 = 86_400;

/// Copies every file of `from`'s Yard Log of `branch` into the same folder of `to`'s tree.
fn bring(from: &Yard, branch: &str, to: &Yard) {
    copy(&from.folder(branch), &to.folder(branch));
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

/// The root of `branch`'s Yard Log, from the top of the tree.
fn root(branch: &str) -> String {
    format!(".yard/{branch}/yardlog.yaml")
}

/// `main`, whose commits hold the Yard Log of each of `held`, which reached it at the time
/// given, in seconds, where one is.
fn on_main(held: &[(&str, Option<u64>)]) -> GitScenario {
    held.iter().fold(
        GitScenario::clean_on("main").committed("tip", &[]),
        |scenario, (branch, reached)| {
            let scenario = scenario.holding("HEAD", &root(branch), "1111111");
            match reached {
                Some(at) => scenario.adding("main", &root(branch), &[("2222222".to_owned(), *at)]),
                None => scenario,
            }
        },
    )
}

/// Runs `loft publish` in `yard`'s tree on `git`, with `extra` arguments.
fn publish(yard: &Yard, git: &GitScenario, extra: &[&str]) -> Output {
    let mut args = vec!["publish"];
    args.extend_from_slice(extra);
    yard.scratch
        .loft_with(&args, Some(git), &Clock::fixed(EPOCH))
}

/// The labels file of `branch`'s Yard Log, where there is one.
fn labels_of(yard: &Yard, branch: &str) -> Option<Labels> {
    let bytes = fs::read(yard.folder(branch).join("labels.yaml")).ok()?;
    Some(read_labels(&bytes).unwrap())
}

/// The key of the Yard Log `yard` is on.
fn key_of(yard: &Yard) -> String {
    yard.read("s1", &[])["yardLog"]["key"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The branch `yard` is on.
fn branch_of(yard: &Yard) -> String {
    yard.read("s1", &[])["branch"].as_str().unwrap().to_owned()
}

#[test]
fn shipped_assemblies_take_the_labels_after_the_highest_held_in_the_order_they_reached_the_branch()
{
    // Merged on the 3rd as the forge says, though its Yard Log was committed first.
    let tree = approved_to_ship();
    let merged = [
        "--merge-commit",
        "m1m1m1m",
        "--merged-at",
        "2026-01-03T00:00:00Z",
    ];
    let (output, shipped) = pr(&tree, "merged", &merged);
    assert!(output.status.success(), "{shipped}");
    // Merged on the 2nd, with no merge recorded.
    let later = started_with(Yard::on("feat/later"));
    bring(&later, "feat/later", &tree);
    // Labeled A-4 by an earlier publish.
    let held = started_with(Yard::on("feat/held"));
    let held_text = format!(
        "format: yardlabels/1\nassembly: {}\nlabel: A-4\n",
        key_of(&held)
    );
    fs::write(held.folder("feat/held").join("labels.yaml"), &held_text).unwrap();
    bring(&held, "feat/held", &tree);
    let gone = started_with(Yard::on("feat/gone"));
    let (output, closed) = dropped(&gone, &["Not wanted."]);
    assert!(output.status.success(), "{closed}");
    bring(&gone, "feat/gone", &tree);
    let branch = branch_of(&tree);
    let git = on_main(&[
        (&branch, Some(EPOCH)),
        ("feat/later", Some(EPOCH + DAY)),
        ("feat/held", Some(EPOCH)),
        ("feat/gone", Some(EPOCH)),
    ]);

    let output = publish(&tree, &git, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let later_key = key_of(&later);
    let later_labels = labels_of(&tree, "feat/later").unwrap();
    assert_eq!(later_labels.label.to_string(), "A-5");
    assert_eq!(
        fs::read_to_string(tree.folder("feat/later").join("labels.yaml")).unwrap(),
        format!("format: yardlabels/1\nassembly: {later_key}\nlabel: A-5\n")
    );
    assert_eq!(labels_of(&tree, &branch).unwrap().label.to_string(), "A-6");
    assert_eq!(
        fs::read_to_string(tree.folder("feat/held").join("labels.yaml")).unwrap(),
        held_text
    );
    assert_eq!(labels_of(&tree, "feat/gone"), None);
    let printed = stdout(&output);
    assert!(
        printed.contains(&format!(
            "labeled the Assembly \"feat/later\" {later_key} as A-5: commit \
             .yard/feat/later/labels.yaml with the publish"
        )),
        "{printed}"
    );
    assert_eq!(
        printed.matches("labeled the Assembly").count(),
        2,
        "{printed}"
    );

    let before = snapshot(&tree.scratch.0);
    let again = publish(&tree, &git, &[]);
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    assert!(!stdout(&again).contains("labeled"), "{}", stdout(&again));
    assert_eq!(snapshot(&tree.scratch.0), before);
}

#[test]
fn an_assembly_that_the_branch_s_commits_do_not_hold_is_given_no_label() {
    let tree = approved_to_ship();
    let before = snapshot(&tree.folder(&branch_of(&tree)));
    let output = publish(&tree, &GitScenario::clean_on("main"), &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(snapshot(&tree.folder(&branch_of(&tree))), before);
    assert!(!stdout(&output).contains("labeled"), "{}", stdout(&output));
}

#[test]
fn the_labels_file_binds_each_node_of_the_approved_spec_diff_to_its_label_after_the_publish() {
    let yard = specifying(Yard::with_spec());
    yard.scratch.edit(
        SHARE,
        "An edit made through the link is refused.",
        "An edit made through the link is refused, and the link says so.",
    );
    yard.scratch.edit(
        SHARE,
        "      - key: 00000000-0000-4000-8000-000000000034\n        name: \"The link opens the \
         list read-only, as RQ-99 once required.\"\n",
        "      - name: \"The link opens the list and refuses every edit.\"\n",
    );
    assert_eq!(yard.loft(&["fmt"])["outcome"], "formatted");
    let sent = yard.write("s1", &specified("view", "spec"), &["--send"]);
    assert_eq!(sent["outcome"], "written", "{sent}");
    approve(&yard, "spec");
    let radius = assembly(&yard)["specDiff"]["blastRadius"].clone();
    let removed = &radius["removed"][0];
    assert_eq!(
        removed["key"], "00000000-0000-4000-8000-000000000034",
        "{radius}"
    );
    let removed_label = removed["label"].as_str().unwrap().to_owned();

    let branch = branch_of(&yard);
    let git = on_main(&[(&branch, Some(EPOCH))]);
    let output = publish(&yard, &git, &["--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let published: Value = serde_json::from_slice(&output.stdout).unwrap();
    let labels = labels_of(&yard, &branch).unwrap();
    assert_eq!(labels.label.to_string(), "A-1");
    assert_eq!(labels.nodes.len(), 3, "{labels:?}");
    let files = FileStore::open(&yard.scratch.0)
        .unwrap()
        .read_files()
        .unwrap();
    let tree = ReadTree::read(&files).unwrap();
    let bindings = &tree.document().bindings;
    for bound in &labels.nodes {
        let key = Key::parse(&bound.node.to_string()).unwrap();
        let held = bindings.get(key).map(|binding| binding.label.to_string());
        assert_eq!(bound.label, held, "{}", bound.node);
    }
    let named = |key: &str| {
        labels
            .nodes
            .iter()
            .find(|bound| bound.node.to_string() == key)
            .and_then(|bound| bound.label.clone())
    };
    assert_eq!(
        named("00000000-0000-4000-8000-000000000034"),
        Some(removed_label)
    );
    let allocated = published["allocated"].as_array().unwrap();
    let added = labels
        .nodes
        .iter()
        .find(|bound| {
            bound.node.to_string() != "00000000-0000-4000-8000-000000000034"
                && bound.node.to_string() != "00000000-0000-4000-8000-000000000036"
        })
        .unwrap();
    assert!(
        allocated
            .iter()
            .any(|given| given["key"] == added.node.to_string()
                && Some(given["label"].as_str().unwrap()) == added.label.as_deref()),
        "{published}"
    );
    assert!(stderr(&output).contains("as A-1"), "{}", stderr(&output));

    let read = assembly(&yard);
    assert_eq!(read["label"], "A-1", "{read}");
    assert_eq!(read["labeledNodes"].as_array().map(Vec::len), Some(3));
}

//! `loft publish` on the publish branch labeling the shipped Assemblies its `.yard/` holds: each
//! one neither dropped nor labeled takes the next `A-<n>`, in the order it was merged, in
//! a labels file of its own beside its root, which binds each node of its approved spec diff to
//! the label that node holds after the publish. The Assemblies are built on their own branches,
//! then their folders are brought into one tree on `main`, as merges bring them.

use std::fs;
use std::process::Output;

use loftspec::change::publish::ReadTree;
use loftspec::identity::Key;
use loftspec_store::FileStore;
use serde_json::Value;
use software_plant::{Clock, GitScenario};
use yardlog::assembly::labels::Labels;
use yardlog::codec::labels::read_labels;

use super::{NOTE, Paths, approved_to_ship, branch_of, dropped, paths, pr, taken_over};
use crate::common::snapshot::{copy_tree, snapshot};
use crate::common::yard::Yard;
use crate::common::{EPOCH, stderr, stdout};
use crate::yard::assembly::specify::SHARE;
use crate::yard::assembly::{approve, assembly, specified, specifying, started_with};

/// A day, in seconds.
const DAY: u64 = 86_400;

/// Copies every file of `from`'s Yard Log of `branch` into the same folder of `to`'s tree.
fn bring(from: &Yard, branch: &str, to: &Yard) {
    copy_tree(&from.folder(branch), &to.folder(branch));
}

/// `main`, whose commits hold the Yard Log of each of `held` as `yard`'s tree does, which reached
/// it at the time given, in seconds.
fn on_main(yard: &Yard, held: &[(&str, u64)]) -> GitScenario {
    held.iter().fold(
        GitScenario::clean_on("main").committed("tip", &[]),
        |scenario, (branch, at)| {
            let held = yard.held_by(scenario, "HEAD", branch);
            yard.brought_by(held, "main", branch, ("2222222", *at))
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

#[test]
fn shipped_assemblies_take_the_labels_after_the_highest_held_in_the_order_they_were_merged() {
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
    let held = [
        (branch.as_str(), EPOCH),
        ("feat/later", EPOCH + DAY),
        ("feat/held", EPOCH),
        ("feat/gone", EPOCH),
    ];
    let git = on_main(&tree, &held);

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
    labels_none(&tree, &GitScenario::clean_on("main"), &branch_of(&tree));
}

/// Publishes in `tree`'s tree on `git`, and asserts that the publish gives no label and leaves the
/// Yard Log of `branch` as it was.
fn labels_none(tree: &Yard, git: &GitScenario, branch: &str) {
    let before = snapshot(&tree.folder(branch));
    let output = publish(tree, git, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(!stdout(&output).contains("labeled"), "{}", stdout(&output));
    assert_eq!(snapshot(&tree.folder(branch)), before);
}

/// `git` as it is where the merge commit `2222222`, which brought the Yard Log of `branch`, held in
/// `tree`, to `main`, merged another branch alone, cut from `branch`, which has gone on to `a2a2a2a`
/// since.
fn only_with_another(tree: &Yard, git: GitScenario, branch: &str) -> GitScenario {
    let git = git.with_branch(branch);
    tree.cut_and_merged(git, "main", (branch, "a2a2a2a"), "2222222")
}

#[test]
fn an_assembly_that_only_another_branch_brought_is_given_no_label_until_its_own_is_merged() {
    let tree = approved_to_ship();
    let branch = branch_of(&tree);
    let git = only_with_another(&tree, on_main(&tree, &[(&branch, EPOCH)]), &branch);
    labels_none(&tree, &git, &branch);

    let merged = git
        .descending("6e6e6e6", &["2222222", "a2a2a2a"])
        .at_tip("main", "6e6e6e6");
    let output = publish(&tree, &merged, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let labels = labels_of(&tree, &branch).unwrap();
    assert_eq!(labels.label.to_string(), "A-1");
}

#[test]
fn an_assembly_with_no_recorded_merge_takes_its_number_by_the_merge_of_its_own_branch() {
    // Another branch brought its Yard Log on the 1st, and its own was merged on the 3rd: into the
    // publish branch, or into its base branch, which a release merged on the 4th, once the branch
    // had gone on.
    for into in ["main", "develop"] {
        let tree = approved_to_ship();
        let branch = branch_of(&tree);
        let second = started_with(Yard::on("feat/second"));
        bring(&second, "feat/second", &tree);
        let git = on_main(&tree, &[(&branch, EPOCH)]);
        let git = only_with_another(&tree, git, &branch);
        let git = tree.held_by(git, "HEAD", "feat/second");
        let git = tree.brought_by(git, "main", "feat/second", ("4444444", EPOCH + DAY));
        let git = match into {
            "main" => git
                .descending("6e6e6e6", &["2222222", "a2a2a2a"])
                .changing("6e6e6e6", EPOCH + 2 * DAY, &[&tree.root_of(&branch).0])
                .at_tip("main", "6e6e6e6"),
            base => merged_into(&tree, git, base, &branch)
                .descending("7e7e7e7", &["2222222", "6e6e6e6"])
                .at_tip("main", "7e7e7e7"),
        };
        let output = publish(&tree, &git, &[]);
        assert_eq!(output.status.code(), Some(0), "{into}: {}", stderr(&output));
        let label = |branch: &str| labels_of(&tree, branch).unwrap().label.to_string();
        assert_eq!(label("feat/second"), "A-1", "{into}");
        assert_eq!(label(&branch), "A-2", "{into}");
    }
}

/// `git` as it is once the merge commit `6e6e6e6` merged `branch`, whose Yard Log `tree` holds and
/// whose tip was `a2a2a2a`, into `base` on the 3rd; `branch` has gone on to `a3a3a3a` since.
fn merged_into(tree: &Yard, git: GitScenario, base: &str, branch: &str) -> GitScenario {
    let (root, text) = tree.root_of(branch);
    let git = git.with_branch(base).holding(base, &root, &text);
    tree.brought_by(git, base, branch, ("6e6e6e6", EPOCH + 2 * DAY))
        .descending("6e6e6e6", &["d0d0d0d", "a2a2a2a"])
        .descending("a3a3a3a", &["a2a2a2a"])
        .at_tip(base, "6e6e6e6")
        .at_tip(branch, "a3a3a3a")
}

#[test]
fn an_assembly_merged_into_a_base_branch_that_no_release_carried_yet_is_given_no_label() {
    // The publish branch holds its Yard Log from another branch alone.
    let tree = approved_to_ship();
    let branch = branch_of(&tree);
    let git = only_with_another(&tree, on_main(&tree, &[(&branch, EPOCH)]), &branch);
    let git = merged_into(&tree, git, "develop", &branch);
    labels_none(&tree, &git, &branch);
}

#[test]
fn an_assembly_whose_branch_only_stands_on_what_a_release_merged_takes_its_label_after_its_merge() {
    let tree = approved_to_ship();
    let branch = branch_of(&tree);
    let (root, text) = tree.root_of(&branch);
    // A branch cut from its own was merged into `develop` by `3333333`, its own was moved onto that
    // commit and has gone on to `a2a2a2a`, and the release `2222222` merged `develop`.
    let git = on_main(&tree, &[(&branch, EPOCH)]).with_branch(&branch);
    let git = tree.cut_and_merged(git, "develop", (&branch, "a2a2a2a"), "3333333");
    let git = git.with_branch("develop").holding("develop", &root, &text);
    let git = tree
        .brought_by(git, "develop", &branch, ("3333333", EPOCH))
        .descending("a2a2a2a", &["3333333"])
        .changing("a2a2a2a", EPOCH + DAY, &[&root])
        .descending("2222222", &["d0d0d0d", "3333333"])
        .at_tip("main", "2222222");
    labels_none(&tree, &git, &branch);
    // So it is where `develop` was then moved on to the release.
    let forwarded = tree.brought_by(git.clone(), "develop", &branch, ("2222222", EPOCH));
    labels_none(&tree, &forwarded.at_tip("develop", "2222222"), &branch);

    let released = git
        .descending("6e6e6e6", &["3333333", "a2a2a2a"])
        .changing("6e6e6e6", EPOCH + 2 * DAY, &[&root])
        .at_tip("develop", "6e6e6e6")
        .descending("7e7e7e7", &["2222222", "6e6e6e6"])
        .changing("7e7e7e7", EPOCH + 3 * DAY, &[&root])
        .at_tip("main", "7e7e7e7");
    let output = publish(&tree, &released, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let labels = labels_of(&tree, &branch).unwrap();
    assert_eq!(labels.label.to_string(), "A-1");
}

#[test]
fn an_assembly_whose_branch_was_taken_over_unchanged_takes_its_number_by_its_last_change() {
    let mut tree = approved_to_ship();
    tree.clock = Clock::fixed(EPOCH + 2 * DAY);
    assert_eq!(tree.write("s1", NOTE, &[])["outcome"], "written");
    let second = started_with(Yard::on("feat/second"));
    bring(&second, "feat/second", &tree);
    let taken = Paths {
        base: "main".to_owned(),
        ..paths(&tree)
    };
    // The first commit of its branch brought its Yard Log on the 1st, and the publish branch took
    // the branch over once it held its last change, on the 3rd; another was merged on the 2nd.
    let git = on_main(&tree, &[("feat/second", EPOCH + DAY)]);
    let git = tree.held_by(git, "HEAD", &taken.branch);
    let git = git.with_branch(&taken.branch);
    let git = taken_over(git, &taken, ("a0a0a0a", EPOCH), &taken.branch, "c1c1c1c");
    let output = publish(&tree, &git, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let label = |branch: &str| labels_of(&tree, branch).unwrap().label.to_string();
    assert_eq!(label("feat/second"), "A-1");
    assert_eq!(label(&taken.branch), "A-2");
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
    let git = on_main(&yard, &[(&branch, EPOCH)]);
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

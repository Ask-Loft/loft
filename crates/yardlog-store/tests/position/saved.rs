//! `git.yaml` in Yard Log's folder: a write that records an Act saves where the branch the
//! worktree is on stands in git, once it has a commit and where the position has changed.

use std::fs;
use std::path::PathBuf;

use serde_json::json;
use software_plant::GitScenario;
use software_plant::git::{Call, HeadCall};
use yardlog::codec::position::{self, Kept, Position};
use yardlog::write::respond;
use yardlog_store::git::YardGit;
use yardlog_store::{YardStore, YardStoreError};

use crate::common::{Scratch, Tree, agent, at, read, simulated, write_with_git};

pub const HEAD: &str = "1111111111111111111111111111111111111111";
pub const MOVED: &str = "2222222222222222222222222222222222222222";
pub const MERGE_BASE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const REBASED: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// The git of `feat/x` in `tree`: its head `head`, and where it left `develop` `merge_base`, each
/// none where git has none.
pub fn scenario(tree: &Tree, head: Option<&str>, merge_base: Option<&str>) -> GitScenario {
    let mut scenario = tree.on("feat/x");
    if let Some(head) = head {
        scenario = scenario.committed(head, &[]);
    }
    if let Some(merge_base) = merge_base {
        scenario = scenario.base("refs/heads/develop", merge_base);
    }
    scenario
}

/// A store, and the git that `scenario` scripts, installed in a plant of its own.
pub struct Standing {
    pub store: YardStore,
    pub git: YardGit,
    _plant: Scratch,
}

impl Standing {
    pub fn new(store: YardStore, scenario: &GitScenario) -> Self {
        let plant = Scratch::new();
        Self {
            store,
            git: simulated(scenario, &plant.0),
            _plant: plant,
        }
    }

    /// `feat/x`'s store in `tree`, its head `head` and its merge base with `develop`
    /// [`MERGE_BASE`].
    pub fn at_head(tree: &Tree, head: &str) -> Self {
        Self::new(
            tree.store("feat/x"),
            &scenario(tree, Some(head), Some(MERGE_BASE)),
        )
    }

    /// A write of a note `id`, opening Yard Log with its stage where the branch has none: the
    /// files it wrote.
    pub fn note(&self, id: &str) -> Vec<String> {
        let batch = json!([
            { "id": "s", "kind": "stage", "title": "S" },
            { "id": id, "kind": "note", "stage": "s", "markdown": "N" },
        ]);
        write_with_git(&self.store, &self.git, &batch).written
    }
}

pub fn git_yaml(tree: &Tree, branch: &str) -> PathBuf {
    tree.top().join(".yard").join(branch).join(position::FILE)
}

/// The position `feat/x`'s `git.yaml` holds, with the time of its write.
fn kept(tree: &Tree) -> Option<(Position, yardlog::Time)> {
    let bytes = fs::read(git_yaml(tree, "feat/x")).ok()?;
    match position::read(&bytes).unwrap() {
        Kept::Position(position, saved) => Some((position, saved)),
        Kept::Other(format) => panic!("{format}"),
    }
}

fn position_of(head: &str, merge_base: Option<&str>) -> Position {
    Position {
        branch: "feat/x".to_owned(),
        head: head.to_owned(),
        base: "develop".to_owned(),
        merge_base: merge_base.map(str::to_owned),
    }
}

#[test]
fn the_write_that_opens_yard_log_on_a_branch_with_a_commit_saves_its_git_yaml() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    assert_eq!(
        kept(&tree),
        Some((position_of(HEAD, Some(MERGE_BASE)), at(1)))
    );
}

#[test]
fn a_write_on_a_branch_with_no_commit_yet_saves_no_git_yaml() {
    let tree = Tree::new();
    let unborn = Standing::new(tree.store("feat/x"), &scenario(&tree, None, None));
    unborn.note("n1");
    unborn.note("n2");
    assert!(!git_yaml(&tree, "feat/x").exists());
}

#[test]
fn a_write_after_a_commit_on_the_branch_saves_git_yaml_with_the_new_head() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    Standing::at_head(&tree, MOVED).note("n2");
    assert_eq!(
        kept(&tree),
        Some((position_of(MOVED, Some(MERGE_BASE)), at(2)))
    );
}

#[test]
fn a_write_after_a_rebase_onto_a_newer_base_saves_the_new_head_and_merge_base() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    let rebased = scenario(&tree, Some(MOVED), Some(REBASED));
    Standing::new(tree.store("feat/x"), &rebased).note("n2");
    assert_eq!(
        kept(&tree),
        Some((position_of(MOVED, Some(REBASED)), at(2)))
    );
}

#[test]
fn a_write_that_finds_the_position_git_yaml_holds_rewrites_only_the_files_of_its_change() {
    let tree = Tree::new();
    let standing = Standing::at_head(&tree, HEAD);
    let opened = standing.note("n1");
    assert!(opened.contains(&format!(".yard/feat/x/{}", position::FILE)));
    let before = fs::read(git_yaml(&tree, "feat/x")).unwrap();
    let stage = read(&standing.store).root.stages[0].key;
    let mut written = standing.note("n2");
    assert_eq!(fs::read(git_yaml(&tree, "feat/x")).unwrap(), before);
    written.sort();
    let expected = [
        format!(".yard/feat/x/{stage}.yaml"),
        ".yard/feat/x/yardlog.yaml".to_owned(),
    ];
    assert_eq!(written, expected, "a later time alone saves nothing");
}

#[test]
fn closing_yard_log_saves_git_yaml_where_the_position_has_changed() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    let closing = Standing::at_head(&tree, MOVED);
    closing
        .store
        .update_with_git(Some(&closing.git), |current| {
            let mut log = current.unwrap();
            respond::close(&mut log, agent(), at(9)).unwrap();
            Ok::<_, YardStoreError>((log, ()))
        })
        .unwrap();
    assert_eq!(
        kept(&tree),
        Some((position_of(MOVED, Some(MERGE_BASE)), at(9)))
    );
}

#[test]
fn a_write_that_records_no_act_saves_no_git_yaml() {
    let tree = Tree::new();
    Standing::new(tree.store("feat/x"), &scenario(&tree, None, None)).note("n1");
    let committed = Standing::at_head(&tree, HEAD);
    committed
        .store
        .update_with_git(Some(&committed.git), |current| {
            Ok::<_, YardStoreError>((current.unwrap(), ()))
        })
        .unwrap();
    assert!(!git_yaml(&tree, "feat/x").exists());
}

#[test]
fn a_write_into_the_yard_log_of_a_branch_the_worktree_is_not_on_leaves_its_git_yaml() {
    let tree = Tree::new();
    let merged = Standing::new(
        YardStore::new(tree.located("feat/x").on("feat/merged")).unwrap(),
        &scenario(&tree, Some(HEAD), Some(MERGE_BASE)),
    );
    merged.note("n1");
    assert!(!git_yaml(&tree, "feat/merged").exists());
    let held = "format: yardgit/1\nbranch: \"feat/merged\"\nhead: x\nbase: \"develop\"\nmergeBase: null\nat: 2026-01-01T00:00:00Z\n";
    fs::write(git_yaml(&tree, "feat/merged"), held).unwrap();
    merged.note("n2");
    assert_eq!(
        fs::read_to_string(git_yaml(&tree, "feat/merged")).unwrap(),
        held
    );
}

#[test]
fn a_git_yaml_of_a_format_this_loft_does_not_write_is_left_as_it_is() {
    let tree = Tree::new();
    let standing = Standing::at_head(&tree, HEAD);
    standing.note("n1");
    let newer = "format: yardgit/2\nbranch: \"feat/x\"\n";
    fs::write(git_yaml(&tree, "feat/x"), newer).unwrap();
    standing.note("n2");
    assert_eq!(
        fs::read_to_string(git_yaml(&tree, "feat/x")).unwrap(),
        newer
    );
}

#[test]
fn a_git_yaml_that_does_not_read_is_saved_over_with_the_position() {
    let tree = Tree::new();
    let standing = Standing::at_head(&tree, HEAD);
    standing.note("n1");
    fs::write(git_yaml(&tree, "feat/x"), "format: [\n").unwrap();
    standing.note("n2");
    assert_eq!(
        kept(&tree),
        Some((position_of(HEAD, Some(MERGE_BASE)), at(2)))
    );
}

#[test]
fn a_base_that_names_nothing_or_shares_no_history_gives_a_null_merge_base() {
    let tree = Tree::new();
    Standing::new(tree.store("feat/x"), &scenario(&tree, Some(HEAD), None)).note("n1");
    assert_eq!(kept(&tree).unwrap().0.merge_base, None);
    let other = Tree::new();
    let unrelated = scenario(&other, Some(HEAD), None).unrelated("refs/heads/develop");
    Standing::new(other.store("feat/x"), &unrelated).note("n1");
    let text = fs::read_to_string(git_yaml(&other, "feat/x")).unwrap();
    assert!(text.contains("mergeBase: null\n"), "{text}");
}

#[test]
fn where_git_fails_the_write_is_saved_and_git_yaml_left_as_it_is() {
    let tree = Tree::new();
    Standing::at_head(&tree, HEAD).note("n1");
    let before = fs::read(git_yaml(&tree, "feat/x")).unwrap();
    let failing = scenario(&tree, Some(MOVED), Some(MERGE_BASE)).failing(
        Call::Head(HeadCall::Commit),
        128,
        "fatal: something broke\n",
    );
    Standing::new(tree.store("feat/x"), &failing).note("n2");
    let n2 = yardlog::Handle::parse("n2").unwrap();
    assert!(read(&tree.store("feat/x")).find(&n2).is_some());
    assert_eq!(fs::read(git_yaml(&tree, "feat/x")).unwrap(), before);
}

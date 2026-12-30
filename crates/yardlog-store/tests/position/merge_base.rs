//! The merge base an Assembly keeps in its `assembly` section (the Feature "Follow the base"): a
//! write of its Yard Log that records an Act finds the branch's merge base with its base as git
//! last fetched it, from the remote-tracking branch the local base branch tracks, and keeps it
//! beside the one it replaces where it differs from the one kept; `git.yaml` keeps the merge base
//! with the local base branch, as before.

use serde_json::json;
use software_plant::GitScenario;
use yardlog::YardLog;
use yardlog::codec::position::{self, Kept};
use yardlog::input::read_batch;
use yardlog::record::assembly::MergeBase;
use yardlog::write::start::{Start, start};
use yardlog::write::{Context, Reports};
use yardlog_store::YardStoreError;

use super::saved::{HEAD, MERGE_BASE, Standing, git_yaml};
use crate::common::{Tree, agent, at, read};

/// Where the branch left `origin/develop`, as git last fetched it, before and after a rebase.
const FETCHED: &str = "cccccccccccccccccccccccccccccccccccccccc";
const REFETCHED: &str = "dddddddddddddddddddddddddddddddddddddddd";

/// The git of `feat/x` in `tree`, its head [`HEAD`]: its local `develop`, which it left at
/// [`MERGE_BASE`], tracks `origin/develop`, of the remote `origin`, which it left at `fetched`.
fn tracking(tree: &Tree, fetched: &str) -> GitScenario {
    tree.on("feat/x")
        .committed(HEAD, &[])
        .with_config("remote.origin.url", "https://forge.example/shelf.git")
        .tracking("develop", "origin/develop")
        .base("refs/heads/develop", MERGE_BASE)
        .base("refs/remotes/origin/develop", fetched)
}

/// A write by `standing` at `seconds`: the start of an Assembly where the branch has no Yard Log,
/// else a note `id`.
fn written(standing: &Standing, seconds: u64, id: &str) {
    let batch = json!([{ "id": id, "kind": "note", "stage": "build", "markdown": "N" }]);
    let inputs = read_batch(&batch).unwrap();
    standing
        .store
        .update_with_git(Some(&standing.git), |current: Option<YardLog>| {
            let Some(mut log) = current else {
                let begun = Start {
                    branch: "feat/x".to_owned(),
                    base: "develop".to_owned(),
                    name: None,
                    at: at(seconds),
                    agent: agent(),
                    head: Some(HEAD.to_owned()),
                };
                return Ok::<_, YardStoreError>((start(&begun).unwrap().0, ()));
            };
            let context = Context {
                at: at(seconds),
                agent: agent(),
                base: None,
                send: false,
            };
            yardlog::write::write(&mut log, &inputs, &context, &Reports::new()).unwrap();
            Ok((log, ()))
        })
        .unwrap();
}

/// The merge bases the Assembly of `feat/x` in `standing`'s store keeps.
fn kept(standing: &Standing) -> Vec<MergeBase> {
    read(&standing.store)
        .assembly()
        .unwrap()
        .merge_bases
        .clone()
}

/// The merge base `feat/x`'s `git.yaml` holds.
fn in_git_yaml(tree: &Tree) -> Option<String> {
    let bytes = std::fs::read(git_yaml(tree, "feat/x")).unwrap();
    match position::read(&bytes).unwrap() {
        Kept::Position(position, _) => position.merge_base,
        Kept::Other(format) => panic!("{format}"),
    }
}

#[test]
fn the_first_write_of_an_assembly_keeps_its_merge_base_with_the_base_as_last_fetched() {
    let tree = Tree::new();
    let standing = Standing::new(tree.store("feat/x"), &tracking(&tree, FETCHED));
    written(&standing, 0, "n1");
    let log = read(&standing.store);
    let opened = log.root.acts.last().unwrap().clone();
    assert_eq!(
        kept(&standing),
        [MergeBase {
            act: opened,
            commit: FETCHED.to_owned()
        }]
    );
}

#[test]
fn git_yaml_keeps_the_merge_base_with_the_local_base_branch() {
    let tree = Tree::new();
    let standing = Standing::new(tree.store("feat/x"), &tracking(&tree, FETCHED));
    written(&standing, 0, "n1");
    assert_eq!(in_git_yaml(&tree).as_deref(), Some(MERGE_BASE));
    assert_ne!(MERGE_BASE, FETCHED);
}

#[test]
fn a_write_that_finds_the_merge_base_kept_leaves_the_section_as_it_is() {
    let tree = Tree::new();
    let standing = Standing::new(tree.store("feat/x"), &tracking(&tree, FETCHED));
    written(&standing, 0, "n1");
    let before = read(&standing.store).root.assembly;
    written(&standing, 1, "n2");
    let log = read(&standing.store);
    assert_eq!(log.root.revision, 2, "the write recorded an Act");
    assert_eq!(log.root.assembly, before);
}

#[test]
fn a_write_that_finds_another_merge_base_keeps_it_beside_the_one_it_replaces() {
    let tree = Tree::new();
    let first = Standing::new(tree.store("feat/x"), &tracking(&tree, FETCHED));
    written(&first, 0, "n1");
    let rebased = Standing::new(tree.store("feat/x"), &tracking(&tree, REFETCHED));
    written(&rebased, 1, "n2");
    let log = read(&rebased.store);
    let commits: Vec<&str> = (log.assembly().unwrap().merge_bases.iter())
        .map(|kept| kept.commit.as_str())
        .collect();
    assert_eq!(commits, [FETCHED, REFETCHED]);
    let second = &log.assembly().unwrap().merge_bases[1];
    assert_eq!(&second.act, log.root.acts.last().unwrap());
    assert_eq!(in_git_yaml(&tree).as_deref(), Some(MERGE_BASE));
}

#[test]
fn where_git_gives_no_merge_base_with_the_base_the_section_is_left_as_it_is() {
    let tree = Tree::new();
    let unknown = tree.on("feat/x").committed(HEAD, &[]);
    let standing = Standing::new(tree.store("feat/x"), &unknown);
    written(&standing, 0, "n1");
    assert_eq!(kept(&standing), []);
}

//! Publishing a tree that reads, as the publisher's tests do: in a clean repository, at a fixed
//! time, and the tree with what the publish wrote; and verifying a tree against its lock.

use loftspec::canonical::Digest;
use loftspec::change::publish::{
    Lock, Made, Publication, PublishedAt, ReadTree, Refusal, RepoState, Root, Unverified, allocate,
    publish, verify,
};
use loftspec::codec::Files;
use loftspec::model::document::Document;

/// A repository on `branch` with no uncommitted change and nothing stopped.
pub fn clean_on(branch: &str) -> RepoState {
    RepoState {
        branch: Some(branch.to_owned()),
        modified: Vec::new(),
        stopped: None,
    }
}

/// A repository on `main` with no uncommitted change and nothing stopped.
pub fn clean_main() -> RepoState {
    clean_on("main")
}

/// The publish time `seconds` after the epoch.
pub fn at(seconds: u64) -> PublishedAt {
    PublishedAt::from_unix_seconds(seconds).unwrap()
}

/// Publishes a tree that reads, not as its remote.
pub fn publish_files(
    files: &Files,
    repo: &RepoState,
    previous: Option<&Lock>,
    at: PublishedAt,
) -> Result<Publication, Refusal> {
    publish(
        ReadTree::read(files).unwrap(),
        Some(repo),
        previous,
        at,
        Made::NotAsRemote,
    )
}

/// Publishes `files` after `previous` on a clean `main` at 1 000 seconds: the publication, and
/// the tree with what it wrote.
pub fn publish_after(files: &Files, previous: Option<&Lock>) -> (Publication, Files) {
    let publication = publish_files(files, &clean_main(), previous, at(1_000)).unwrap();
    let mut tree = files.clone();
    if let Publication::Published { files: written, .. } = &publication {
        tree.extend(written.clone());
    }
    (publication, tree)
}

/// The tree after a first publish of `files`, which must publish.
pub fn published(files: &Files) -> Files {
    let (publication, tree) = publish_after(files, None);
    assert!(
        matches!(publication, Publication::Published { .. }),
        "the tree is published"
    );
    tree
}

/// The lock of a publication that published.
#[track_caller]
pub fn lock(publication: Publication) -> Lock {
    match publication {
        Publication::Published { lock, .. } => lock,
        other => panic!("the tree is published: {other:?}"),
    }
}

/// Verifies a tree that reads.
pub fn verify_files(files: &Files, lock: &Lock) -> Result<Digest, Unverified> {
    verify(&ReadTree::read(files).unwrap(), lock)
}

/// The root on which the verification of `files` against `lock` fails.
#[track_caller]
pub fn mismatch(files: &Files, lock: &Lock) -> Root {
    match verify_files(files, lock) {
        Err(Unverified::Mismatch { root, .. }) => root,
        other => panic!("a mismatch, not {other:?}"),
    }
}

/// The labels a publish's allocation gives `document`, as text, in the order given.
pub fn allocated(document: &mut Document) -> Vec<String> {
    allocate(document)
        .into_iter()
        .map(|allocated| allocated.label.to_string())
        .collect()
}

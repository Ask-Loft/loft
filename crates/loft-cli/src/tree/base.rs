//! The tree at the commit where HEAD left a base revision, read from git, for the commands that
//! compare the working tree with it. The base is `git merge-base HEAD <revision>`, so a fix made
//! on the revision's side after HEAD left it is not counted against HEAD; a revision HEAD
//! already contains is its own base.

use std::path::Path;

use loftspec::codec::{self, Files, Sites};
use loftspec::model::document::Document;
use loftspec_store::StoreError;
use loftspec_store::repository::{GitCommand, MergeBase};

use crate::stop::Stop;

/// The tree at a base: the commit, and the files of `spec/` there.
pub struct Base {
    pub commit: String,
    pub files: Files,
}

/// The tree at the commit where HEAD left `revision`.
pub fn read(git: &GitCommand, root: &Path, revision: &str) -> Result<Base, Stop> {
    if let Err(error) = git.prefix(root) {
        return Err(match error {
            StoreError::NotARepository(root) => Stop::one(
                "base",
                format!(
                    "{}: not inside a git repository, which a base revision needs",
                    root.display()
                ),
            ),
            error => error.into(),
        });
    }
    let commit = match git.merge_base(root, revision) {
        Ok(MergeBase::Commit(commit)) => commit,
        Ok(MergeBase::Unrelated) => {
            let message = format!("`{revision}` shares no history with HEAD");
            return Err(Stop::one("base", message));
        }
        Err(StoreError::UnknownRevision(revision)) => {
            return Err(Stop::one("base", format!("`{revision}` names no commit")));
        }
        Err(error) => return Err(error.into()),
    };
    let files = git.spec_files_at(root, &commit)?;
    Ok(Base { commit, files })
}

/// The document `spec/` holds at `commit`, read through `git` under `root`; `whose` names that
/// `spec/` in the message of a failure, such as "the main's `spec/`".
///
/// # Errors
///
/// git cannot give the files of `spec/` at `commit`, or they do not read.
pub fn document_at(
    git: &GitCommand,
    root: &Path,
    commit: &str,
    whose: &str,
) -> Result<Document, String> {
    read_at(commit, &files_at(git, root, commit, whose)?)
}

/// The files `spec/` holds at `commit`, through `git` under `root`; `whose` names that `spec/` in
/// the message of a failure.
///
/// # Errors
///
/// git cannot give them.
pub fn files_at(git: &GitCommand, root: &Path, commit: &str, whose: &str) -> Result<Files, String> {
    git.spec_files_at(root, commit)
        .map_err(|error| format!("{whose} at the commit {commit} cannot be read: {error}"))
}

/// The document `files`, of `spec/` at `commit`, read.
///
/// # Errors
///
/// They do not read; the message names the commit.
pub fn read_at(commit: &str, files: &Files) -> Result<Document, String> {
    codec::read(files).map_err(|errors| unread(commit, &errors).lines.join("; "))
}

/// The tree at a base, read: the revision named, the commit, and its document and sites.
pub struct Tree {
    pub revision: String,
    pub commit: String,
    pub document: Document,
    pub sites: Sites,
}

/// The tree at the commit where HEAD left `revision`, read.
pub fn read_tree(git: &GitCommand, root: &Path, revision: &str) -> Result<Tree, Stop> {
    read(git, root, revision)?.tree(revision)
}

impl Base {
    /// Reads the document while keeping the files available for a file comparison.
    pub fn tree(&self, revision: &str) -> Result<Tree, Stop> {
        let (document, sites) =
            codec::read_sited(&self.files).map_err(|errors| unread(&self.commit, &errors))?;
        Ok(Tree {
            revision: revision.to_owned(),
            commit: self.commit.clone(),
            document,
            sites,
        })
    }
}

/// The base's read errors, each naming the commit, as errors of kind `base`.
pub fn unread(commit: &str, errors: &[impl std::fmt::Display]) -> Stop {
    let messages = errors
        .iter()
        .map(|error| format!("the tree at {commit} does not read: {error}"))
        .collect();
    Stop::all("base", messages)
}

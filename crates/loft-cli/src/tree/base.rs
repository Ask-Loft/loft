//! The tree at the commit where HEAD left a base revision, read from git, for the commands that
//! compare the working tree with it. The base is `git merge-base HEAD <revision>`, so a fix made
//! on the revision's side after HEAD left it is not counted against HEAD; a revision HEAD
//! already contains is its own base.

use std::path::Path;

use loftspec::codec::{self, Files, Sites};
use loftspec::compare::diff::FileDifference;
use loftspec::model::document::{Companions, Document};
use loftspec_store::StoreError;
use loftspec_store::repository::{GitCommand, MergeBase};
use serde_json::{Value, json};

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

/// The tree at a base, read: the revision named, the commit, its document and sites, and the
/// texts of the files beside the document.
pub struct Tree {
    pub revision: String,
    pub commit: String,
    pub document: Document,
    pub sites: Sites,
    companions: Companions<String>,
}

impl Tree {
    /// The texts of the files the tree held beside its document.
    pub fn companions(&self) -> Companions<&str> {
        Companions {
            lint: self.companions.lint.as_deref(),
            monitoring: self.companions.monitoring.as_deref(),
        }
    }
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
        let texts =
            codec::companions(&self.files).map_err(|error| unread(&self.commit, &[error]))?;
        Ok(Tree {
            revision: revision.to_owned(),
            commit: self.commit.clone(),
            document,
            sites,
            companions: Companions {
                lint: texts.lint.map(str::to_owned),
                monitoring: texts.monitoring.map(str::to_owned),
            },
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

/// The files beside the document that differ from a base's, as a command's JSON lists them.
pub fn files_json(files: &[FileDifference]) -> Vec<Value> {
    (files.iter())
        .map(|file| json!({ "path": file.path.to_string(), "change": file.change.as_str() }))
        .collect()
}

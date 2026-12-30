//! Where an agent's call reaches Yard Log: the worktree that holds the agent's directory, the
//! branch it is on, the repository's common directory, and the directory git keeps for the
//! worktree, under which Yard Log's locks, leases and journals lie. Git never checks one branch
//! out in two worktrees, so the tree and the branch name one branch's Yard Log.

use std::path::{Path, PathBuf};

use yardlog::SubmissionKey;

use crate::YardStoreError;
use crate::git::YardGit;
use loft_ports::lock::{self, Locked};

/// The worktree a call runs in, and what git says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The top of the worktree.
    pub tree: PathBuf,
    /// The branch whose Yard Log a call reaches: the branch the worktree is on, unless the call
    /// takes the worktree as on another; none on a detached HEAD.
    pub branch: Option<String>,
    /// The branch the worktree is on, as git says, whichever branch `branch` names; none on a
    /// detached HEAD.
    pub checked_out: Option<String>,
    /// The repository's common directory, which every worktree of the repository shares.
    pub common_dir: PathBuf,
    /// `yard` under the worktree's own git directory.
    pub git_yard: PathBuf,
}

impl Place {
    /// The worktree that holds `dir`, the directory a call runs in.
    ///
    /// # Errors
    ///
    /// `dir` is in no repository, or git fails or cannot be run.
    pub fn locate(git: &YardGit, dir: &Path) -> Result<Self, YardStoreError> {
        // git prints its directories from the one it runs in, resolved on disk.
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
        let (tree, common_dir, git_yard) = git.locate(&dir)?;
        let branch = git.branch(&dir)?;
        Ok(Self {
            checked_out: branch.clone(),
            branch,
            common_dir,
            git_yard,
            tree,
        })
    }

    /// The same worktree, taken as on `branch`, whatever branch it is on: where that branch's
    /// Yard Log is kept under it. The branch it is on stays as git said.
    #[must_use]
    pub fn on(&self, branch: &str) -> Self {
        Self {
            branch: Some(branch.to_owned()),
            ..self.clone()
        }
    }

    /// The branch, refusing a detached HEAD.
    ///
    /// # Errors
    ///
    /// The worktree is on a detached HEAD.
    pub fn branch(&self) -> Result<&str, YardStoreError> {
        self.branch
            .as_deref()
            .ok_or_else(|| YardStoreError::Detached(self.tree.clone()))
    }

    /// The file of the lease on a submission, under the worktree's git directory.
    #[must_use]
    pub fn lease_path(&self, submission: SubmissionKey) -> PathBuf {
        self.git_yard
            .join("leases")
            .join(format!("{submission}.lease"))
    }

    /// Takes the lease on a submission, for as long as the returned lock is held, or none where
    /// another wait holds it.
    ///
    /// # Errors
    ///
    /// The lease's file cannot be created, opened or locked.
    pub fn lease(&self, submission: SubmissionKey) -> Result<Option<Locked>, YardStoreError> {
        Ok(lock::try_lock(&self.lease_path(submission))?)
    }

    /// Whether a wait holds the lease on a submission now.
    ///
    /// # Errors
    ///
    /// The lease's file cannot be opened or locked.
    pub fn is_leased(&self, submission: SubmissionKey) -> Result<bool, YardStoreError> {
        Ok(lock::is_held(&self.lease_path(submission))?)
    }

    /// Takes the lease on a submission, as [`Self::lease`] does, and records `holder`, who the
    /// wait that holds it is, beside it.
    ///
    /// # Errors
    ///
    /// The lease's file cannot be locked, or its holder's file cannot be written.
    pub fn lease_as(
        &self,
        submission: SubmissionKey,
        holder: &[u8],
    ) -> Result<Option<Locked>, YardStoreError> {
        Ok(lock::try_lock_as(&self.lease_path(submission), holder)?)
    }

    /// Who holds the lease on a submission, as its holder recorded it, read without taking the
    /// lease: none where no wait has named itself as holding it.
    ///
    /// # Errors
    ///
    /// The holder's file cannot be read.
    pub fn lease_holder(
        &self,
        submission: SubmissionKey,
    ) -> Result<Option<Vec<u8>>, YardStoreError> {
        Ok(lock::holder(&self.lease_path(submission))?)
    }
}

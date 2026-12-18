//! A wave's parent (the Feature "Nest a branch under a stage"): the Yard Log of the parent's
//! branch, where the machine holds one, found in the worktree that is on that branch, or else
//! under `.yard/<branch>/` of the store's own worktree, where a merge brings it in a repository
//! that commits `.yard/`.

use yardlog::YardLog;

use super::{Held, YardStore};
use crate::git::YardGit;
use crate::{Place, YardStoreError};

impl YardStore {
    /// The Yard Log of `branch`, a wave's parent's, as the worktree on that branch holds it, else
    /// as this store's worktree holds it under `.yard/<branch>/`: none where neither holds one
    /// this `loft` reads.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or a Yard Log found cannot be read.
    pub fn parent_log(
        &self,
        git: &YardGit,
        branch: &str,
    ) -> Result<Option<YardLog>, YardStoreError> {
        let on_branch = git
            .worktrees(&self.place.tree)?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(branch));
        if let Some(worktree) = on_branch {
            let there = Place::locate(git, &worktree.tree)?.on(branch);
            if let Some(log) = Self::new(there)?.readable()? {
                return Ok(Some(log));
            }
        }
        Self::new(self.place.on(branch))?.readable()
    }

    /// Yard Log as this store holds it, where it holds one of a format this `loft` reads.
    fn readable(&self) -> Result<Option<YardLog>, YardStoreError> {
        if !self.folder().is_dir() {
            return Ok(None);
        }
        Ok(match self.read()? {
            Held::Log(log) => Some(*log),
            Held::Absent | Held::Newer(_) => None,
        })
    }
}

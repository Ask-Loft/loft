//! A wave's parent (the Feature "Nest a branch under a stage"): the root of the Yard Log of the
//! parent's branch, where the machine holds one, found in the worktree that is on that branch, or
//! else under `.yard/<branch>/` of the store's own worktree, where a merge brings it in a
//! repository that commits `.yard/`.

use yardlog::log::Root;

use super::YardStore;
use crate::files::Folder;
use crate::git::YardGit;
use crate::{Place, YardStoreError};

impl YardStore {
    /// The root of the Yard Log of `branch`, a wave's parent's, as the worktree on that branch
    /// holds it, else as this store's worktree holds it under `.yard/<branch>/`: none where
    /// neither holds one this `loft` reads.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or a root found cannot be read.
    pub fn parent_root(&self, git: &YardGit, branch: &str) -> Result<Option<Root>, YardStoreError> {
        let on_branch = git
            .worktrees(&self.place.tree)?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(branch));
        if let Some(worktree) = on_branch
            && Folder::of(&worktree.tree, branch)?.path().is_dir()
        {
            let there = Place::locate(git, &worktree.tree)?.on(branch);
            if let Some(root) = Self::new(there)?.readable_root()? {
                return Ok(Some(root));
            }
        }
        Self::new(self.place.on(branch))?.readable_root()
    }

    /// Yard Log's root as this store holds it, where it holds one of a format this `loft` reads;
    /// a missing folder is not read, so that no lock is taken in it.
    fn readable_root(&self) -> Result<Option<Root>, YardStoreError> {
        if !self.folder().is_dir() {
            return Ok(None);
        }
        Ok(self.read_root()?.and_then(Result::ok))
    }
}

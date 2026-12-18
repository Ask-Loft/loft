//! A wave's parent (the Feature "Nest a branch under a stage"): the root of the Yard Log of the
//! parent's branch, where the machine holds one, found in the worktree that is on that branch, or
//! else under `.yard/<branch>/` of the store's own worktree, where a merge brings it in a
//! repository that commits `.yard/`.

use yardlog::Format;
use yardlog::log::Root;

use super::YardStore;
use crate::files::Folder;
use crate::git::YardGit;
use crate::{Place, YardStoreError};

impl YardStore {
    /// The root of the Yard Log of `branch`, a wave's parent's, as the worktree on that branch
    /// holds it, else as this store's worktree holds it under `.yard/<branch>/`: none where
    /// neither holds one, or `branch` is this store's own, and the format of a root newer than
    /// this `loft` reads. A branch is never its own parent, and reading its root would wait on
    /// the lock a write of it holds.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, `branch` names no folder of Yard Log, or a root found cannot be
    /// read.
    pub fn parent_root(
        &self,
        git: &YardGit,
        branch: &str,
    ) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        if branch == self.branch {
            return Ok(None);
        }
        let on_branch = git
            .worktrees(&self.place.tree)?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(branch));
        if let Some(worktree) = on_branch
            && Folder::of(&worktree.tree, branch)?.path().is_dir()
        {
            let there = Place::locate(git, &worktree.tree)?.on(branch);
            if let Some(root) = Self::new(there)?.root_if_any()? {
                return Ok(Some(root));
            }
        }
        Self::new(self.place.on(branch))?.root_if_any()
    }

    /// Yard Log's root as this store holds it, as [`Self::read_root`] gives it; a missing folder
    /// is not read, so that no lock is taken in it.
    fn root_if_any(&self) -> Result<Option<Result<Root, Format>>, YardStoreError> {
        if !self.folder().is_dir() {
            return Ok(None);
        }
        self.read_root()
    }
}

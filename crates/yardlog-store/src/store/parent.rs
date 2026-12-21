//! A wave's parent (the Feature "Nest a branch under a stage"): the root of the Yard Log of the
//! parent's branch, where the machine holds one, found in the worktree that is on that branch, or
//! else under `.yard/<branch>/` of the store's own worktree, where a merge brings it in a
//! repository that commits `.yard/`. A sub-assembly's main is read whole, and only from the
//! worktree on its branch: by that branch as the sub-assembly starts, and by its key once the
//! sub-assembly's root names it; a main's sub-assembly is read the same way, by its branch.

use std::path::Path;

use yardlog::log::Root;
use yardlog::{Format, YardLogKey};

use super::{Held, YardStore};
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

    /// The Yard Log of `branch`, whole, as the worktree on that branch holds it, with that
    /// worktree taken as on it: a sub-assembly's main's as the sub-assembly starts (the Feature
    /// "Start a sub-assembly"), or a main's sub-assembly's as the main records its merge (the
    /// Feature "Ship a split feature"). None where no worktree is on `branch`, the one on it holds
    /// no Yard Log of it, or `branch` is this store's own. It is never looked for under this
    /// store's worktree, since the other's own worktree is where its Yard Log takes the record.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, `branch` names no folder of Yard Log, or a file of the Yard Log
    /// found does not read.
    pub fn log_on(
        &self,
        git: &YardGit,
        branch: &str,
    ) -> Result<Option<(Place, Held)>, YardStoreError> {
        if branch == self.branch {
            return Ok(None);
        }
        let on_branch = git
            .worktrees(&self.place.tree)?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(branch));
        let Some(worktree) = on_branch else {
            return Ok(None);
        };
        if !Folder::of(&worktree.tree, branch)?.path().is_dir() {
            return Ok(None);
        }
        let there = Place::locate(git, &worktree.tree)?.on(branch);
        match Self::new(there.clone())?.read()? {
            Held::Absent => Ok(None),
            held => Ok(Some((there, held))),
        }
    }

    /// The Yard Log whose key is `key`, a sub-assembly's main's (the Feature "Accept a
    /// sub-assembly's part in its main"), whole, as the worktree on its branch holds it: the first
    /// worktree on a branch other than this store's whose Yard Log of that branch has the key.
    /// None where no worktree holds it; a worktree whose root does not read is passed over.
    ///
    /// # Errors
    ///
    /// git fails or cannot be run, or a file of the Yard Log found does not read.
    pub fn main_by_key(
        &self,
        git: &YardGit,
        key: YardLogKey,
    ) -> Result<Option<(Place, Held)>, YardStoreError> {
        let others = (git.worktrees(&self.place.tree)?.into_iter())
            .filter_map(|worktree| Some((worktree.branch?, worktree.tree)))
            .filter(|(branch, _)| *branch != self.branch);
        for (branch, tree) in others {
            let Some(there) = Self::held_on(git, &tree, &branch) else {
                continue;
            };
            let store = Self::new(there.clone())?;
            if let Ok(Some(Ok(root))) = store.root_if_any()
                && root.key == key
            {
                return Ok(Some((there, store.read()?)));
            }
        }
        Ok(None)
    }

    /// The place of the Yard Log of `branch` in the worktree at `tree`, where that worktree holds
    /// its folder.
    fn held_on(git: &YardGit, tree: &Path, branch: &str) -> Option<Place> {
        let folder = Folder::of(tree, branch).ok()?;
        folder.path().is_dir().then_some(())?;
        Some(Place::locate(git, tree).ok()?.on(branch))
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

//! Where the branch stands in git, saved as `git.yaml` by a write of its Yard Log (the Feature
//! "Keep the branch's position in git"): only by a write that records an Act, only for the branch
//! the worktree is on, only once the branch has a commit, and only where the position differs
//! from the one the file holds. Where git fails, the file is left as it is and the write goes on.
//! The same write of an Assembly's Yard Log keeps in its `assembly` section the branch's merge
//! base with its base as git last fetched it, where it differs from the one kept (the Feature
//! "Follow the base"); `git.yaml` keeps the merge base with the local base branch.

use loft_ports::journal::Changes;
use yardlog::YardLog;
use yardlog::codec::position::{self, Kept, Position};
use yardlog::record::assembly::MergeBase;

use super::YardStore;
use crate::git::YardGit;

impl YardStore {
    /// Keeps in the `assembly` section of `next`, written from Yard Log at the revision `before`,
    /// the branch's merge base with its base as git last fetched it, as `git` answers, beside the
    /// one it replaces, where the write records an Act for the branch the worktree is on and finds
    /// it other than the one kept. A plain or closed Yard Log, git's failure and a base with no
    /// merge base leave the section as it is.
    pub(super) fn keep_merge_base(&self, git: &YardGit, before: u64, next: &mut YardLog) {
        if next.root.revision <= before
            || next.is_closed()
            || self.place.checked_out.as_deref() != Some(self.branch.as_str())
        {
            return;
        }
        let Some(act) = next.root.acts.last().cloned() else {
            return;
        };
        let base = next.root.base.clone();
        let Some(assembly) = next.root.assembly.as_deref_mut() else {
            return;
        };
        let Ok(Some((_, commit))) = git.fetched_merge_base(self.tree(), &base) else {
            return;
        };
        // The list is kept in the order of its Acts, so the last is the one kept.
        let kept = assembly.merge_bases.last().map(|kept| kept.commit.as_str());
        if kept != Some(commit.as_str()) {
            assembly.merge_bases.push(MergeBase { act, commit });
        }
    }

    /// Puts into `changes` the `git.yaml` of where the branch stands, as `git` answers, as `next`
    /// is written from Yard Log at the revision `before`, and gives its bytes; none where the write
    /// saves none. The cheap checks come first, and git is asked only where they pass.
    pub(super) fn save_position(
        &self,
        git: &YardGit,
        changes: &mut Changes,
        before: u64,
        next: &YardLog,
    ) -> Option<Vec<u8>> {
        // Each Act raises the revision, and a write that records none leaves it as it was.
        if next.root.revision <= before
            || self.place.checked_out.as_deref() != Some(self.branch.as_str())
        {
            return None;
        }
        let held = match self.folder.read(position::FILE).ok()? {
            None => None,
            Some(bytes) => match position::read(&bytes) {
                Ok(Kept::Other(_)) => return None,
                Ok(Kept::Position(held, _)) => Some(held),
                Err(_) => None,
            },
        };
        let tree = self.tree();
        let position = Position {
            branch: self.branch.clone(),
            head: git.head(tree).ok()??,
            base: next.root.base.clone(),
            merge_base: git.merge_base(tree, &next.root.base).ok()?,
        };
        if held.as_ref() == Some(&position) {
            return None;
        }
        let at = next.root.acts.last()?.at;
        let bytes = position::write(&position, at).into_bytes();
        changes
            .write
            .insert(self.folder.rel_path(position::FILE), bytes.clone());
        Some(bytes)
    }
}
